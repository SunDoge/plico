//! Focus, navigation and pointer intent for in-window menus.
use super::*;
use crate::modal::contains;
use std::time::Duration;

// MyGO ui/popovermenu.go, menuAimGrace and towardSubmenu (MIT,
// 74c3f26d8725e839a611e7ce0ef38388a906db20).
pub(super) const REACH_UNAVAILABLE: bool = cfg!(target_os = "windows");
const SUBMENU_AIM_GRACE: Duration = Duration::from_millis(300);

pub(crate) struct SubmenuAim {
    target: Entity,
    child: Entity,
    pub(crate) until: Duration,
}

fn toward_submenu(bounds: [f32; 4], from: (f64, f64), to: (f64, f64)) -> bool {
    let [left, top, right, bottom] = bounds.map(f64::from);
    let edge = if from.0 < left {
        left
    } else if from.0 > right {
        right
    } else {
        return false;
    };
    if (to.0 - from.0) * (edge - from.0) <= 0. || bottom <= top {
        return false;
    }
    let side =
        |a: (f64, f64), b: (f64, f64)| (b.0 - a.0) * (to.1 - a.1) - (b.1 - a.1) * (to.0 - a.0);
    let areas = [
        side(from, (edge, top)),
        side((edge, top), (edge, bottom)),
        side((edge, bottom), from),
    ];
    areas.iter().all(|&v| v >= 0.) || areas.iter().all(|&v| v <= 0.)
}
#[derive(Clone, Copy)]
struct MenuChoice {
    item: Entity,
    group: Option<Entity>,
    checked: bool,
}

// MyGO ui/popovermenu.go menuStops: a group's checked item represents it,
// or its first available command when none are checked.
fn menu_choices(engine: &Engine, panel: Entity, include_disabled: bool) -> Vec<MenuChoice> {
    fn visit(
        engine: &Engine,
        entity: Entity,
        group: Option<Entity>,
        choices: &mut Vec<MenuChoice>,
        include_disabled: bool,
    ) {
        let Some(node) = engine.node(entity) else {
            return;
        };
        if node.style.layout.display == plico::Display::None
            || node.style.semantic_hidden
            || (!include_disabled && node.style.disabled)
        {
            return;
        }
        if node.style.role.is_some_and(plico::WidgetRole::is_menu_item) {
            choices.push(MenuChoice {
                item: entity,
                group,
                checked: node.style.checked,
            });
            return;
        }
        let group = group.or_else(|| node.style.layout.drawn_menu_group.then_some(entity));
        for &child in node.children {
            visit(engine, child, group, choices, include_disabled);
        }
    }

    let mut choices = Vec::new();
    visit(engine, panel, None, &mut choices, include_disabled);
    choices
}

fn menu_stops(choices: &[MenuChoice]) -> Vec<usize> {
    let mut stops: Vec<usize> = Vec::new();
    for (at, choice) in choices.iter().enumerate() {
        if let Some(group) = choice.group
            && let Some(last) = stops.last_mut()
            && choices[*last].group == Some(group)
        {
            if choice.checked && !choices[*last].checked {
                *last = at;
            }
        } else {
            stops.push(at);
        }
    }
    stops
}

pub(super) fn initial_focus(engine: &Engine, panel: Entity, last: bool) -> Entity {
    let choices = menu_choices(engine, panel, REACH_UNAVAILABLE);
    let stops = menu_stops(&choices);
    let stop = if last { stops.last() } else { stops.first() };
    stop.map_or(panel, |&at| choices[at].item)
}

impl Adapter {
    pub(super) fn drawn_menu_start(&self, engine: &Engine) -> Option<usize> {
        let levels = &self.modal_stack;
        let (root, opener) = *levels.last()?;
        if self.departing_popup == Some(root)
            || !(engine.node(root)?.style.layout.drawn_context_panel
                || opener
                    .and_then(|id| engine.node(id))
                    .is_some_and(|node| node.style.layout.menu_on_press))
            || engine.node(Self::overlay_panel(engine, root)?)?.style.role
                != Some(plico::WidgetRole::Menu)
        {
            return None;
        }
        let mut index = levels.len() - 1;
        while index > 0
            && engine
                .node(levels[index].0)?
                .style
                .layout
                .popup_after_anchor
        {
            let parent = Self::overlay_panel(engine, levels[index - 1].0)?;
            if !levels[index]
                .1
                .is_some_and(|item| contains(engine, parent, item))
            {
                break;
            }
            index -= 1;
        }
        Some(index)
    }

    // The standard popover menu has a release-triggered opener and keeps direct
    // item focus, but hosts the same directional and pointer-driven submenus.
    pub(super) fn menu_navigation_start(&self, engine: &Engine) -> Option<usize> {
        self.drawn_menu_start(engine).or_else(|| {
            let root = self.modal_root()?;
            let panel = Self::overlay_panel(engine, root)?;
            if engine.node(panel)?.style.role != Some(plico::WidgetRole::Menu) {
                return None;
            }
            self.modal_stack
                .iter()
                .rposition(|&(level, _)| level == root)
        })
    }

    pub(crate) fn unavailable_menu_row(&self, engine: &Engine, entity: Entity) -> Option<Entity> {
        self.drawn_menu_start(engine)?;
        let row = std::iter::successors(Some(entity), |&id| engine.parent(id)).find(|&id| {
            engine
                .node(id)
                .is_some_and(|node| node.style.role.is_some_and(plico::WidgetRole::is_menu_item))
        })?;
        (engine.node(row)?.style.disabled && self.drawn_menu_level(engine, row).is_some())
            .then_some(row)
    }

    pub(crate) fn drawn_menu_focused_panel(&self, engine: &Engine) -> Option<Entity> {
        let focused = self.focused?;
        if !engine
            .node(focused)?
            .style
            .role
            .is_some_and(plico::WidgetRole::is_menu_item)
        {
            return None;
        }
        let level = self.drawn_menu_level(engine, focused)?;
        Self::overlay_panel(engine, self.modal_stack[level].0)
    }

    pub(crate) fn project_drawn_menus(
        &self,
        engine: &Engine,
        nodes: &mut [plico_renderer::SemanticNode],
    ) {
        let Some(start) = self.drawn_menu_start(engine) else {
            return;
        };
        let node_indices: HashMap<_, _> =
            nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        for (level, &(root, _)) in self.modal_stack.iter().enumerate().skip(start) {
            let Some(panel) = Self::overlay_panel(engine, root) else {
                continue;
            };
            let choices = menu_choices(engine, panel, true);
            let mut sizes = HashMap::new();
            let mut positions = HashMap::new();
            for choice in &choices {
                *sizes.entry(choice.group).or_insert(0) += 1;
            }
            for choice in &choices {
                let position = positions.entry(choice.group).or_insert(0);
                *position += 1;
                if let Some(&i) = node_indices.get(&crate::adapter::semantic_id(choice.item)) {
                    nodes[i].states.set_position = Some(*position);
                    nodes[i].states.set_size = Some(sizes[&choice.group]);
                }
            }
            let active = self
                .focused
                .filter(|focused| choices.iter().any(|c| c.item == *focused))
                .or_else(|| {
                    self.modal_stack
                        .get(level + 1)
                        .and_then(|&(_, opener)| opener)
                });
            if let Some(&i) = node_indices.get(&crate::adapter::semantic_id(panel)) {
                nodes[i].states.focus_target = true;
                nodes[i].active_descendant = active.map(crate::adapter::semantic_id);
            }
        }
    }

    fn drawn_menu_level(&self, engine: &Engine, entity: Entity) -> Option<usize> {
        self.find_menu_level(engine, entity, self.drawn_menu_start(engine)?)
    }

    fn find_menu_level(&self, engine: &Engine, entity: Entity, start: usize) -> Option<usize> {
        (start..self.modal_stack.len()).rev().find(|&index| {
            Self::overlay_panel(engine, self.modal_stack[index].0)
                .is_some_and(|panel| contains(engine, panel, entity))
        })
    }

    pub(super) fn delay_submenu_hover(
        &mut self,
        engine: &Engine,
        hit: Option<Entity>,
        previous: Option<(f64, f64)>,
    ) -> bool {
        let delayed =
            hit.zip(previous)
                .zip(self.pointer_position)
                .and_then(|((target, from), to)| {
                    if !engine
                        .node(target)?
                        .style
                        .role
                        .is_some_and(plico::WidgetRole::is_menu_item)
                    {
                        return None;
                    }
                    let &(child, opener) = self
                        .modal_stack
                        .get(self.drawn_menu_level(engine, target)? + 1)?;
                    if opener == Some(target) {
                        return None;
                    }
                    if from == to {
                        return self
                            .submenu_aim
                            .take()
                            .filter(|aim| aim.target == target && aim.child == child);
                    }
                    let bounds = self
                        .backend_id(Self::overlay_panel(engine, child)?)
                        .and_then(|id| self.visual_bounds(id))?;
                    toward_submenu(bounds, from, to).then(|| SubmenuAim {
                        target,
                        child,
                        until: engine.time().now.saturating_add(SUBMENU_AIM_GRACE),
                    })
                });
        self.submenu_aim = delayed;
        self.submenu_aim.is_some()
    }

    pub(crate) fn expire_submenu_aim(&mut self, engine: &mut Engine) -> bool {
        if self
            .submenu_aim
            .as_ref()
            .is_none_or(|aim| aim.until > engine.time().now)
        {
            return false;
        }
        let aim = self.submenu_aim.take().unwrap();
        let Some((x, y)) = self.pointer_position else {
            return false;
        };
        if !self.modal_stack.iter().any(|&(root, _)| root == aim.child) {
            return false;
        }
        if engine.node(aim.target).is_some_and(|n| n.style.disabled) {
            if self
                .hit_surface(engine, plico_renderer::Point { x, y })
                .and_then(|id| self.unavailable_menu_row(engine, id))
                != Some(aim.target)
            {
                return false;
            }
            self.hover_unavailable_menu_row(engine, aim.target);
            return true;
        }
        if self.hit(engine, x, y) != Some(aim.target) {
            return false;
        }
        self.hovered = Some(aim.target);
        self.focused = Some(aim.target);
        self.focus_visible = false;
        engine.set_hovered(self.hovered);
        engine.set_focus_state(self.focused, false);
        self.submenu_hover(engine, aim.target)
    }

    pub(super) fn hover_unavailable_menu_row(&mut self, engine: &mut Engine, row: Entity) {
        self.hovered = None;
        self.focus_visible = false;
        self.focused = if REACH_UNAVAILABLE {
            Some(row)
        } else {
            self.drawn_menu_level(engine, row)
                .and_then(|level| Self::overlay_panel(engine, self.modal_stack[level].0))
        };
        engine.set_hovered(None);
        engine.set_focus_state(self.focused, false);
        self.submenu_hover(engine, row);
    }

    pub(super) fn submenu_hover(&mut self, engine: &mut Engine, hit: Entity) -> bool {
        let Some(style) = engine.node(hit).map(|row| row.style) else {
            return false;
        };
        if !style.role.is_some_and(plico::WidgetRole::is_menu_item) {
            return false;
        }
        let Some(index) = self
            .menu_navigation_start(engine)
            .and_then(|start| self.find_menu_level(engine, hit, start))
        else {
            return false;
        };
        let mut changed = false;
        if let Some(&(child, opener)) = self.modal_stack.get(index + 1) {
            if opener == Some(hit) {
                return false;
            }
            engine.queue_click(child);
            changed = true;
        }
        if !style.disabled && style.layout.menu_on_press && style.expanded == Some(false) {
            engine.queue_click(hit);
            changed = true;
        }
        changed
    }

    pub(super) fn menu_type_select(
        &mut self,
        engine: &Engine,
        panel: Entity,
        key: &plico::KeyEvent,
    ) -> bool {
        if !(key.modifiers.is_empty() || key.modifiers == plico::Modifiers::SHIFT) {
            return false;
        }
        let text = match key.key.as_str() {
            "Space" | " " => " ",
            text if text.chars().count() == 1
                && !text.chars().any(|c| c.is_control() || c.is_whitespace()) =>
            {
                text
            }
            _ => return false,
        };
        let Some(container) = self.backend_id(panel) else {
            return false;
        };
        let now = engine.time().now;
        if text == " "
            && !(self.typeahead.0 == Some(container) && self.typeahead.1.in_progress(now))
        {
            return false;
        }
        let items: Vec<_> = menu_choices(engine, panel, REACH_UNAVAILABLE)
            .into_iter()
            .map(|choice| choice.item)
            .collect();
        let at = items.iter().position(|&item| Some(item) == self.focused);
        if let Some(next) = self.type_select_in(engine, container, &items, at, text, now) {
            self.focused = Some(next);
            self.focus_visible = true;
            self.reveal_focus = true;
        }
        true
    }

    pub(super) fn drawn_menu_navigate(
        &mut self,
        engine: &Engine,
        panel: Entity,
        name: &str,
        into: &str,
        out: &str,
    ) -> bool {
        let vertical = matches!(name, "ArrowUp" | "ArrowDown" | "Home" | "End");
        let horizontal = name == into || name == out;
        if !(vertical || horizontal) {
            return false;
        }
        let choices = menu_choices(engine, panel, REACH_UNAVAILABLE);
        let at = choices
            .iter()
            .position(|choice| Some(choice.item) == self.focused);
        let next = if vertical {
            let stops = menu_stops(&choices);
            let group = at.and_then(|i| choices[i].group);
            let current = stops
                .iter()
                .position(|&i| Some(i) == at || group.is_some() && choices[i].group == group);
            match name {
                "Home" => stops.first(),
                "End" => stops.last(),
                "ArrowUp" => current
                    .filter(|&i| i > 0)
                    .and_then(|i| stops.get(i - 1))
                    .or_else(|| stops.last()),
                _ => current
                    .and_then(|i| stops.get(i + 1))
                    .or_else(|| stops.first()),
            }
            .map(|&i| choices[i].item)
        } else {
            let Some(group) = at.and_then(|i| choices[i].group) else {
                return false;
            };
            let items: Vec<_> = choices
                .iter()
                .filter(|c| c.group == Some(group))
                .map(|c| c.item)
                .collect();
            let at = items.iter().position(|&e| Some(e) == self.focused).unwrap();
            let next = if name == into {
                at + 1
            } else {
                at + items.len() - 1
            };
            Some(items[next % items.len()])
        };
        if let Some(next) = next {
            self.focused = Some(next);
            self.focus_visible = true;
            self.reveal_focus = true;
        }
        true
    }
}
