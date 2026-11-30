// Read-only edit menus follow MyGO ui/menu.go and ui/textselection.go.
use super::link::LinkTarget;
use super::*;
use plico::{
    ContextMenuInvocation, ContextMenuItem, Direction, InlineLinkMenuSelection, MenuKeyboardFocus,
};
use plico_renderer::PointerEvent;

const COPY: &str = "copy";
const SELECT_ALL: &str = "select-all";
const COPY_SOURCE: &str = "copy-source";

pub(crate) struct MenuTarget {
    owner: Entity,
    sequence: u64,
    selection: (Endpoint, Endpoint),
    can_copy: bool,
    can_copy_source: bool,
    custom: Option<(LinkTarget, Vec<String>)>,
}

#[derive(Default)]
pub(super) struct Menus {
    press: Option<(PointerId, Entity, Option<LinkTarget>)>,
    sequence: u64,
    pending: Option<(ContextMenuInvocation, MenuTarget)>,
}

impl Menus {
    pub(super) fn cancel_press(&mut self) {
        self.press = None;
    }
}

impl Adapter {
    // An inline menu takes precedence over its ancestor fallback menu.
    pub(crate) fn selection_menu_pointer(
        &mut self,
        engine: &Engine,
        event: PointerEvent,
        custom_hit: Option<Entity>,
        surface_hit: Option<Entity>,
    ) -> bool {
        if event.phase == PointerPhase::Up {
            let Some((pointer, owner, pressed_link)) = self.selection.menus.press.take() else {
                return false;
            };
            if pointer == event.properties.id {
                let link = pressed_link
                    .filter(|link| self.link_at(engine, link.owner, event.position) == Some(*link));
                if pressed_link.is_none() || link.is_some() {
                    self.open_selection_menu(engine, owner, event.position, false, link);
                }
                return true;
            }
            self.selection.menus.press = Some((pointer, owner, pressed_link));
            return false;
        }
        if event.phase != PointerPhase::Down {
            return false;
        }
        let Some(owner) = surface_hit
            .and_then(|entity| self.backend_id(entity))
            .and_then(|node| self.selection_group(engine, node))
        else {
            return false;
        };
        let point = self
            .selection_point(engine, event.position, false)
            .filter(|point| {
                self.selection
                    .paragraphs
                    .iter()
                    .any(|p| p.entity == point.entity && p.group == owner)
            });
        let link = point.and_then(|point| {
            if !std::iter::successors(surface_hit, |&entity| engine.parent(entity))
                .any(|entity| entity == point.entity)
            {
                return None;
            }
            let target = self.link_at(engine, point.entity, event.position)?;
            self.link_menu_destination(engine, owner, target)?;
            Some(target)
        });
        if custom_hit.is_some_and(|hit| {
            link.is_none_or(|link| {
                !std::iter::successors(engine.parent(link.owner), |&entity| engine.parent(entity))
                    .any(|ancestor| ancestor == hit)
            })
        }) {
            return false;
        }
        let Some(first) = self.selection.paragraphs.iter().find(|p| p.group == owner) else {
            return false;
        };
        let inside_selection = if let Some(point) = point {
            self.selected_ranges().iter().any(|&(entity, start, end)| {
                entity == point.entity && (start..=end).contains(&point.byte)
            })
        } else {
            self.selection_owner() == Some(owner)
        };
        if !inside_selection {
            let caret = point.unwrap_or(Endpoint {
                entity: first.entity,
                byte: 0,
            });
            self.selection.anchor = Some(caret);
            self.selection.head = Some(caret);
            self.selection_dirty = true;
        }
        self.selection.dragging = false;
        self.selection.last_press = None;
        self.selection.start = None;
        self.pressed = None;
        if let Some((buffer, _)) = self.focused.take().and_then(|e| engine.input(e)) {
            buffer.edit(plico::InputEdit::ClearPreedit);
        }
        if cfg!(target_os = "windows") {
            self.selection.menus.press = Some((event.properties.id, owner, link));
        } else {
            self.open_selection_menu(engine, owner, event.position, false, link);
        }
        true
    }

    pub(super) fn selection_menu_at_caret(&mut self, engine: &Engine) -> bool {
        let focused = self.focused_inline_link(engine);
        let target = if let Some(link) = focused {
            let Some(destination) = link.link(engine) else {
                return false;
            };
            Endpoint {
                entity: link.owner,
                byte: destination.range().start,
            }
        } else if let Some(caret) = self.selection.head.filter(|_| self.focused.is_none()) {
            caret
        } else {
            return false;
        };
        let Some(owner) = self
            .selection
            .paragraphs
            .iter()
            .find(|p| p.entity == target.entity)
            .map(|p| p.group)
        else {
            return false;
        };
        let link = focused
            .or_else(|| {
                let index = engine
                    .inline_links(target.entity)
                    .iter()
                    .position(|link| link.range().contains(&target.byte))?;
                LinkTarget::new(engine, target.entity, index)
            })
            .filter(|&link| self.link_menu_destination(engine, owner, link).is_some());
        if focused.is_some() && link.is_none() {
            return false;
        }
        let Some((x, y)) = (|| {
            let head = target;
            let paragraph = self
                .selection
                .paragraphs
                .iter()
                .find(|p| p.entity == head.entity)?;
            let id = self.backend_id(head.entity)?;
            let node = self.placed.get(*self.placed_indices.get(&id)?)?;
            let caret = paragraph.layout.caret_rect(head.byte)?;
            let [left, top, right, bottom] = self.visible_bounds(id)?;
            let caret = [
                caret[0] + node.content_origin[0],
                caret[1] + node.content_origin[1],
                caret[2] + node.content_origin[0],
                caret[3] + node.content_origin[1],
            ];
            let [x, _, _, y] = self.visual_rect(id, caret.map(f64::from))?;
            Some((
                x.clamp(f64::from(left), f64::from(right)),
                y.clamp(f64::from(top), f64::from(bottom)),
            ))
        })() else {
            return false;
        };
        if !self.selected_ranges().iter().any(|&(entity, start, end)| {
            entity == target.entity && (start..=end).contains(&target.byte)
        }) && focused.is_some()
        {
            self.selection.anchor = Some(target);
            self.selection.head = Some(target);
        }
        self.open_selection_menu(engine, owner, Point { x, y }, true, link)
    }

    fn open_selection_menu(
        &mut self,
        engine: &Engine,
        owner: Entity,
        at: Point,
        keyboard: bool,
        link: Option<LinkTarget>,
    ) -> bool {
        let Some(selection) = self.selection.anchor.zip(self.selection.head) else {
            return false;
        };
        let Some(layout) = engine
            .node(owner)
            .filter(|node| node.style.selectable && !node.style.disabled)
        else {
            return false;
        };
        if self.selection_owner() != Some(owner) || !self.modal_allows(engine, owner) {
            return false;
        }
        let Some(labels) = engine.selection_menu_labels(owner) else {
            return false;
        };
        let can_copy = selection.0 != selection.1;
        let can_select_all = self
            .selection
            .paragraphs
            .iter()
            .any(|p| p.group == owner && !p.text.is_empty());
        let can_copy_source = labels.copy_source.is_some();
        let item = |id: &str, label: &str, enabled| ContextMenuItem::Item {
            id: id.into(),
            label: label.into(),
            enabled,
            checked: false,
        };
        let mut items = vec![
            item(COPY, &labels.copy, can_copy),
            ContextMenuItem::Separator,
            item(SELECT_ALL, &labels.select_all, can_select_all),
        ];
        if let Some(label) = &labels.copy_source {
            items.push(item(COPY_SOURCE, label, true));
        }
        let custom = link.and_then(|link| {
            let destination = self.link_menu_destination(engine, owner, link)?;
            let mut custom_items = engine.inline_link_menu(owner)?(destination);
            if custom_items.is_empty() {
                return None;
            }
            let mut commands = Vec::new();
            encode_commands(&mut custom_items, &mut commands);
            if !matches!(custom_items.last(), Some(ContextMenuItem::Separator)) {
                custom_items.push(ContextMenuItem::Separator);
            }
            custom_items.append(&mut items);
            items = custom_items;
            Some((link, commands))
        });
        self.selection.menus.sequence = self.selection.menus.sequence.wrapping_add(1);
        let target = MenuTarget {
            owner,
            sequence: self.selection.menus.sequence,
            selection,
            can_copy,
            can_copy_source,
            custom,
        };
        self.selection.menus.pending = Some((
            ContextMenuInvocation {
                owner,
                tag: None,
                item: None,
                position: Some([at.x.round() as i32, at.y.round() as i32]),
                anchored: false,
                right_to_left: layout.style.layout.direction == Direction::Rtl,
                keyboard_focus: keyboard.then_some(MenuKeyboardFocus::First),
                items,
            },
            target,
        ));
        true
    }

    pub(crate) fn take_selection_menu(
        &mut self,
        engine: &Engine,
    ) -> Option<(ContextMenuInvocation, MenuTarget)> {
        let (request, target) = self.selection.menus.pending.take()?;
        self.selection_menu_is_current(engine, &target)
            .then_some((request, target))
    }

    pub(crate) fn apply_selection_menu(
        &mut self,
        engine: &mut Engine,
        target: MenuTarget,
        command: &str,
    ) -> (bool, Option<ClipboardRequest>) {
        if !self.selection_menu_is_current(engine, &target) {
            return (false, None);
        }
        if let Some((link, commands)) = target.custom
            && let Some(index) = command
                .strip_prefix("link-")
                .and_then(|index| index.parse::<usize>().ok())
            && let Some(command) = commands.get(index)
            && let Some(destination) = self.link_menu_destination(engine, target.owner, link)
        {
            engine.queue_inline_link_menu_selection(
                target.owner,
                InlineLinkMenuSelection {
                    destination: destination.to_owned(),
                    command: command.clone(),
                },
            );
            return (true, None);
        }
        let clipboard = match command {
            SELECT_ALL => {
                self.select_all_text(target.owner);
                None
            }
            COPY if target.can_copy => self.copy_selection(engine, SelectionCopyMode::Display),
            COPY_SOURCE
                if target.can_copy_source
                    && engine
                        .selection_menu_labels(target.owner)
                        .is_some_and(|labels| labels.copy_source.is_some()) =>
            {
                self.copy_selection(engine, SelectionCopyMode::Source)
            }
            _ => None,
        };
        (false, clipboard)
    }

    fn link_menu_destination<'a>(
        &self,
        engine: &'a Engine,
        scope: Entity,
        link: LinkTarget,
    ) -> Option<&'a str> {
        engine.inline_link_menu(scope)?;
        let destination = link.link(engine)?.url();
        (!destination.is_empty()
            && !destination.starts_with('#')
            && self.modal_allows(engine, link.owner)
            && engine
                .node(link.owner)
                .is_some_and(|node| !node.style.disabled))
        .then_some(destination)
    }

    fn selection_menu_is_current(&self, engine: &Engine, target: &MenuTarget) -> bool {
        target.sequence == self.selection.menus.sequence
            && Some(target.selection) == self.selection.anchor.zip(self.selection.head)
            && self.selection_owner() == Some(target.owner)
            && self.modal_allows(engine, target.owner)
            && engine
                .node(target.owner)
                .is_some_and(|node| node.style.selectable && !node.style.disabled)
    }
}

fn encode_commands(items: &mut [ContextMenuItem], commands: &mut Vec<String>) {
    for item in items {
        let (id, enabled) = match item {
            ContextMenuItem::Item { id, enabled, .. }
            | ContextMenuItem::Checkbox { id, enabled, .. } => (id, *enabled),
            ContextMenuItem::Command(command) => (&mut command.id, command.enabled),
            ContextMenuItem::Submenu { items, .. } => {
                encode_commands(items, commands);
                continue;
            }
            ContextMenuItem::Separator => continue,
        };
        if enabled {
            let command = std::mem::replace(id, format!("link-{}", commands.len()));
            commands.push(command);
        } else {
            *id = "link-disabled".into();
        }
    }
}
