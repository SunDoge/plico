//! Keyboard focus traversal, roving tab stops, and directional groups.
use super::*;

impl Adapter {
    pub(super) fn group_caption_focus(&self, engine: &Engine, group: Entity) -> Option<Entity> {
        let mut first = None;
        for &child in &self.tab_order {
            if modal::contains(engine, group, child) {
                if engine.node(child).is_some_and(|node| node.style.checked) {
                    return Some(child);
                }
                first.get_or_insert(child);
            }
        }
        first
    }

    pub(super) fn role_container_of(
        &self,
        engine: &Engine,
        entity: Entity,
    ) -> Option<(NodeId, plico::WidgetRole)> {
        let node = self.nodes.get(&entity)?;
        let mut cursor = self.tree.parent(node.id);
        while let Some(id) = cursor {
            if let Some(&entity) = self.reverse.get(&id)
                && let Some(role) = engine.node(entity).and_then(|n| n.style.role)
                && matches!(
                    role,
                    plico::WidgetRole::TabList
                        | plico::WidgetRole::RadioGroup
                        | plico::WidgetRole::Toolbar
                        | plico::WidgetRole::Tree
                        | plico::WidgetRole::ListBox
                        | plico::WidgetRole::Menu
                )
            {
                return Some((id, role));
            }
            cursor = self.tree.parent(id);
        }
        None
    }

    pub(super) fn focus_items_in(
        &self,
        engine: &Engine,
        container: NodeId,
        role: Option<plico::WidgetRole>,
    ) -> Vec<Entity> {
        self.placed
            .iter()
            .filter_map(|placed| self.reverse.get(&placed.node_id).copied())
            .filter(|entity| self.modal_allows(engine, *entity))
            .filter(|entity| {
                engine.node(*entity).is_some_and(|node| {
                    !node.style.disabled
                        && node.style.tab_stop
                        && node.capabilities().contains(Capabilities::TAB_STOP)
                        && (role != Some(plico::WidgetRole::Tree)
                            || node.style.role == Some(plico::WidgetRole::TreeItem))
                })
            })
            .filter(|entity| {
                if role == Some(plico::WidgetRole::TabList) {
                    return self.tab_list_of(engine, *entity) == Some(container);
                }
                if role == Some(plico::WidgetRole::Tree) {
                    return self.role_container_of(engine, *entity)
                        == Some((container, plico::WidgetRole::Tree));
                }
                let Some(node) = self.nodes.get(entity) else {
                    return false;
                };
                let mut cursor = Some(node.id);
                while let Some(id) = cursor {
                    if id == container {
                        return true;
                    }
                    if role.is_none()
                        && self
                            .reverse
                            .get(&id)
                            .and_then(|&e| engine.node(e))
                            .is_some_and(|n| n.style.layout.focus_group_boundary)
                    {
                        return false;
                    }
                    cursor = self.tree.parent(id);
                }
                false
            })
            .collect()
    }

    fn tab_list_of(&self, engine: &Engine, entity: Entity) -> Option<NodeId> {
        if engine.node(entity)?.style.role != Some(plico::WidgetRole::Tab) {
            return None;
        }
        let (id, role) = self.role_container_of(engine, entity)?;
        (role == plico::WidgetRole::TabList).then_some(id)
    }

    fn focus_group_of(
        &self,
        engine: &Engine,
        entity: Entity,
        outer: bool,
    ) -> Option<(NodeId, plico::FocusAxis)> {
        let node = self.nodes.get(&entity)?;
        let mut cursor = self.tree.parent(node.id);
        let mut group = None;
        while let Some(id) = cursor {
            if let Some(&entity) = self.reverse.get(&id)
                && let Some(axis) = engine.node(entity).and_then(|node| node.style.focus_axis)
            {
                if !outer {
                    return Some((id, axis));
                }
                if group.is_none() || axis.wraps() {
                    group = Some((id, axis));
                }
            }
            if self
                .reverse
                .get(&id)
                .and_then(|&e| engine.node(e))
                .is_some_and(|n| n.style.layout.focus_group_boundary)
            {
                break;
            }
            cursor = self.tree.parent(id);
        }
        group
    }

    pub(super) fn selection_follows_focus(&self, engine: &Engine, entity: Entity) -> bool {
        if let Some(container) = self.tab_list_of(engine, entity) {
            return self
                .reverse
                .get(&container)
                .and_then(|&owner| engine.node(owner))
                .is_some_and(|node| node.style.selection_follows_focus);
        }
        if let Some((container, axis)) = self.focus_group_of(engine, entity, true)
            && axis.wraps()
        {
            return self
                .reverse
                .get(&container)
                .and_then(|&owner| engine.node(owner))
                .is_some_and(|node| node.style.selection_follows_focus);
        }
        self.role_container_of(engine, entity)
            .filter(|&(_, role)| role != plico::WidgetRole::TabList)
            .and_then(|(container, _)| self.reverse.get(&container).copied())
            .and_then(|container| engine.node(container))
            .is_some_and(|node| node.style.selection_follows_focus)
    }

    fn is_radio_group(&self, engine: &Engine, group: NodeId) -> bool {
        self.reverse
            .get(&group)
            .and_then(|&owner| engine.node(owner))
            .is_some_and(|owner| owner.style.role == Some(plico::WidgetRole::RadioGroup))
    }

    pub(super) fn roving_container_of(
        &self,
        engine: &Engine,
        entity: Entity,
    ) -> Option<(NodeId, u8)> {
        if let Some(container) = self.tab_list_of(engine, entity) {
            let priority = 2 * u8::from(engine.node(entity)?.style.selected == Some(true))
                + u8::from(self.focused == Some(entity));
            return Some((container, priority));
        }
        if let Some((container, axis)) = self.focus_group_of(engine, entity, true)
            && axis.is_roving()
        {
            let focused = self.focused == Some(entity);
            let priority =
                if self.is_radio_group(engine, container) {
                    2 * u8::from(engine.node(entity).is_some_and(|item| {
                        item.style.selected == Some(true) || item.style.checked
                    })) + u8::from(focused)
                } else if focused {
                    2
                } else if self.roving_focus.get(&container) == Some(&entity) {
                    1
                } else {
                    0
                };
            return Some((container, priority));
        }
        let node = engine.node(entity)?;
        let (container, role) = self.role_container_of(engine, entity)?;
        let selected = node.style.selected == Some(true) || node.style.checked;
        let focused = self.focused == Some(entity);
        let priority = match (role, node.style.role) {
            (plico::WidgetRole::Tree, Some(plico::WidgetRole::TreeItem)) => {
                4 * u8::from(focused)
                    + 2 * u8::from(self.roving_focus.get(&container) == Some(&entity))
                    + u8::from(selected)
            }
            (plico::WidgetRole::RadioGroup, Some(plico::WidgetRole::RadioButton)) => {
                2 * u8::from(selected) + u8::from(focused)
            }
            _ => return None,
        };
        Some((container, priority))
    }

    pub(super) fn embedded_focus_key(
        &self,
        engine: &Engine,
        entity: Entity,
    ) -> Option<plico::EmbeddedViewKey> {
        let key = *engine.embedded_views().get(&entity)?;
        self.embedded_tab_stops.contains(&key).then_some(key)
    }

    pub(crate) fn set_embedded_view_tab_stops(
        &mut self,
        engine: &Engine,
        views: &[plico::EmbeddedViewKey],
    ) {
        if self.embedded_tab_stops.len() == views.len()
            && views
                .iter()
                .all(|key| self.embedded_tab_stops.contains(key))
        {
            return;
        }
        self.embedded_tab_stops.clear();
        self.embedded_tab_stops.extend(views);
        self.invalidate_semantics();
        self.tab_order = self.roving_tab_order(engine, self.logical_tab_candidates(engine));
        if let Some(entity) = self.focused
            && engine.embedded_views().contains_key(&entity)
            && !self.tab_order.contains(&entity)
        {
            self.focused = None;
        }
    }

    pub(super) fn move_sequential_focus(
        &mut self,
        engine: &Engine,
        backwards: bool,
        exiting: Option<plico::EmbeddedViewKey>,
    ) -> bool {
        if self.tab_order.is_empty() {
            return false;
        }
        let allowed = self.modal_input_scope(engine).map(|scope| {
            self.tab_order
                .iter()
                .copied()
                .filter(|&entity| scope.contains(engine, entity))
                .collect::<Vec<_>>()
        });
        if allowed.as_ref().is_some_and(Vec::is_empty) {
            return false;
        }
        if let Some(key) = exiting {
            let tab_order = allowed.as_deref().unwrap_or(&self.tab_order);
            let Some(origin) = tab_order
                .iter()
                .position(|&e| self.embedded_focus_key(engine, e) == Some(key))
            else {
                return false;
            };
            let (before, from_origin) = tab_order.split_at(origin);
            let after = &from_origin[1..];
            // A single page can own the whole window. Return focus to the
            // host without immediately re-entering the same page.
            let different_view = |&e: &Entity| self.embedded_focus_key(engine, e) != Some(key);
            self.focused = if backwards {
                before
                    .iter()
                    .rev()
                    .chain(after.iter().rev())
                    .copied()
                    .find(different_view)
            } else {
                after.iter().chain(before).copied().find(different_view)
            };
            self.blurred_focus = None;
            self.enter_inline_links(engine, backwards);
        } else if !self.step_inline_link(engine, backwards) {
            let tab_order = allowed.as_deref().unwrap_or(&self.tab_order);
            let len = tab_order.len();
            let at = self.focused.and_then(|entity| {
                // Pointer focus, overlay changes, and roving replacement can
                // invalidate the cursor without rebuilding the whole order.
                self.tab_cursor
                    .filter(|&index| tab_order.get(index) == Some(&entity))
                    .or_else(|| tab_order.iter().position(|&item| item == entity))
                    .or_else(|| {
                        let (group, _) = self.roving_container_of(engine, entity)?;
                        tab_order.iter().position(|&item| {
                            self.roving_container_of(engine, item)
                                .is_some_and(|(owner, _)| owner == group)
                        })
                    })
            });
            let next = if backwards {
                at.map_or(len - 1, |i| (i + len - 1) % len)
            } else {
                at.map_or(0, |i| (i + 1) % len)
            };
            let boundary_next = self
                .focused
                .filter(|&entity| {
                    at.is_none()
                        && engine
                            .node(entity)
                            .is_some_and(|node| node.style.layout.focus_target)
                })
                .and_then(|entity| {
                    Self::tab_from_focus_target(engine, entity, tab_order, backwards)
                });
            self.focused = Some(boundary_next.unwrap_or(tab_order[next]));
            self.tab_cursor = boundary_next.is_none().then_some(next);
            self.enter_inline_links(engine, backwards);
        }
        self.focus_visible = true;
        self.reveal_focus = true;
        true
    }

    // Visual stacking (sticky content, overlays and grips) does not change
    // sequential focus order. Only currently placed nodes take a Tab stop.
    pub(super) fn logical_tab_candidates(&self, engine: &Engine) -> Vec<Entity> {
        let anchors: HashMap<_, _> = self.popup_focus_anchors().collect();
        let mut candidates = Vec::new();
        let mut groups: HashMap<Entity, Vec<Entity>> = HashMap::new();
        let mut pending = vec![(engine.root(), None)];
        while let Some((entity, scope)) = pending.pop() {
            let scope = anchors.get(&entity).copied().or(scope);
            let Some(node) = engine.node(entity) else {
                continue;
            };
            if !node.style.disabled
                && !node.style.checkbox_read_only
                && node.style.tab_stop
                && (node.capabilities().contains(Capabilities::TAB_STOP)
                    || self.embedded_focus_key(engine, entity).is_some()
                    || engine.text_input_client(entity).is_some()
                    || self.hosted_focus_target == Some(entity)
                    || engine.has_activatable_inline_links(entity))
                && self
                    .backend_id(entity)
                    .is_some_and(|id| self.placed_indices.contains_key(&id))
            {
                candidates.push(entity);
                if let Some(anchor) = scope {
                    groups.entry(anchor).or_default().push(entity);
                }
            }
            pending.extend(node.children.iter().rev().map(|child| (*child, scope)));
        }
        if groups.is_empty() {
            return candidates;
        }
        // MyGO ui/scope.go::placePopovers (MIT, 74c3f26d). Only a sequentially
        // focusable anchor changes the natural order. Keep nested groups together.
        let order: HashSet<_> = candidates.iter().copied().collect();
        groups.retain(|anchor, _| order.contains(anchor));
        let attached: HashSet<_> = groups.values().flatten().copied().collect();
        let mut ordered = Vec::with_capacity(candidates.len());
        let mut seen = HashSet::new();
        let mut pending = Vec::new();
        for &start in candidates
            .iter()
            .filter(|e| !attached.contains(e))
            .chain(&candidates)
        {
            pending.push(start);
            while let Some(entity) = pending.pop() {
                if seen.insert(entity) {
                    ordered.push(entity);
                    if let Some(group) = groups.remove(&entity) {
                        pending.extend(group.into_iter().rev());
                    }
                }
            }
        }
        ordered
    }

    fn tab_from_focus_target(
        engine: &Engine,
        focused: Entity,
        order: &[Entity],
        backwards: bool,
    ) -> Option<Entity> {
        let candidates: std::collections::HashSet<_> = order.iter().copied().collect();
        let mut pending = vec![engine.root()];
        let mut previous = None;
        let mut past_focus = false;
        while let Some(entity) = pending.pop() {
            let Some(node) = engine.node(entity) else {
                continue;
            };
            if entity == focused {
                if backwards {
                    return previous;
                }
                past_focus = true;
            } else if candidates.contains(&entity) {
                if past_focus {
                    return Some(entity);
                }
                previous = Some(entity);
            }
            pending.extend(node.children.iter().rev().copied());
        }
        None
    }

    pub(super) fn roving_tab_order(&self, engine: &Engine, candidates: Vec<Entity>) -> Vec<Entity> {
        let mut choices: HashMap<NodeId, (u8, Entity)> = HashMap::new();
        for &entity in &candidates {
            if let Some((container, priority)) = self.roving_container_of(engine, entity) {
                let choice = choices.entry(container).or_insert((priority, entity));
                if priority > choice.0 {
                    *choice = (priority, entity);
                }
            }
        }
        candidates
            .into_iter()
            .filter(|&entity| {
                self.roving_container_of(engine, entity)
                    .is_none_or(|(container, _)| {
                        choices
                            .get(&container)
                            .is_some_and(|choice| choice.1 == entity)
                    })
            })
            .collect()
    }

    pub(super) fn remember_roving_focus(&mut self, engine: &Engine) {
        let Some(focused) = self.focused else {
            return;
        };
        let Some(group) = self
            .focus_group_of(engine, focused, true)
            .filter(|(_, axis)| axis.is_roving())
            .map(|(group, _)| group)
            .or_else(|| {
                let (group, role) = self.role_container_of(engine, focused)?;
                (role == plico::WidgetRole::Tree
                    && engine.node(focused)?.style.role == Some(plico::WidgetRole::TreeItem))
                .then_some(group)
            })
        else {
            return;
        };
        // Radio groups re-enter at their selection, even when accessibility
        // moves focus to another item without activating it.
        if self.is_radio_group(engine, group)
            || engine
                .node(focused)
                .is_none_or(|node| node.style.disabled || !node.style.tab_stop)
        {
            return;
        }
        if self.roving_focus.insert(group, focused) != Some(focused) {
            let slot = self.tab_order.iter().position(|&entity| {
                self.roving_container_of(engine, entity)
                    .is_some_and(|(container, _)| container == group)
            });
            if let Some(slot) = slot {
                self.tab_order[slot] = focused;
            }
        }
    }

    pub(super) fn grouped_menu_trigger(&self, engine: &Engine) -> Option<Entity> {
        let (group, plico::FocusAxis::HorizontalRoving) =
            self.focus_group_of(engine, self.focused?, false)?
        else {
            return None;
        };
        self.focus_items_in(engine, group, None)
            .into_iter()
            .find(|&entity| {
                engine.node(entity).is_some_and(|node| {
                    node.style.role == Some(plico::WidgetRole::MenuButton)
                        && node.style.expanded == Some(false)
                })
            })
    }

    pub(super) fn container_focus_target(
        &self,
        engine: &Engine,
        key: &plico::KeyEvent,
    ) -> Option<Entity> {
        use plico::WidgetRole;
        let focused = self.focused?;
        let group = self.focus_group_of(engine, focused, true);
        let role_group = self.role_container_of(engine, focused);
        let (container, role, axis) = if let Some(container) = self.tab_list_of(engine, focused) {
            if !key.modifiers.is_empty() {
                return None;
            }
            (container, Some(WidgetRole::TabList), None)
        } else if let Some((container, axis)) = group {
            if axis.wraps() && !key.modifiers.is_empty() {
                return None;
            }
            (container, None, Some(axis))
        } else {
            let (container, role) = role_group?;
            (container, Some(role), None)
        };
        let key = key.key.as_str();
        let along = match key {
            "Home" | "End" => true,
            "ArrowRight" | "ArrowLeft" => {
                matches!(
                    axis,
                    Some(
                        plico::FocusAxis::Horizontal
                            | plico::FocusAxis::HorizontalRoving
                            | plico::FocusAxis::HorizontalWrapRoving
                            | plico::FocusAxis::BothRoving
                    )
                ) || matches!(
                    role,
                    Some(WidgetRole::TabList | WidgetRole::Toolbar | WidgetRole::RadioGroup)
                )
            }
            "ArrowDown" | "ArrowUp" => {
                matches!(
                    axis,
                    Some(plico::FocusAxis::Vertical | plico::FocusAxis::BothRoving)
                ) || matches!(
                    role,
                    Some(
                        WidgetRole::Tree
                            | WidgetRole::ListBox
                            | WidgetRole::Menu
                            | WidgetRole::TabList
                            | WidgetRole::RadioGroup
                    )
                )
            }
            _ => false,
        };
        if !along {
            return None;
        }
        let items = self.focus_items_in(engine, container, role);
        if axis == Some(plico::FocusAxis::HorizontalRoving)
            && matches!(key, "ArrowLeft" | "ArrowRight")
        {
            let x = |entity| {
                self.backend_id(entity)
                    .and_then(|id| self.placed_indices.get(&id))
                    .map(|&index| self.placed[index].rect[0])
                    .unwrap_or_default()
            };
            let here = x(focused);
            let in_direction = |&entity: &Entity| {
                if key == "ArrowLeft" {
                    x(entity) < here
                } else {
                    x(entity) > here
                }
            };
            if let Some(segment) = items.into_iter().find(in_direction) {
                return Some(segment);
            }
            let (toolbar, WidgetRole::Toolbar) = role_group? else {
                return None;
            };
            return self
                .focus_items_in(engine, toolbar, Some(WidgetRole::Toolbar))
                .into_iter()
                .filter(in_direction)
                .min_by(|&a, &b| (x(a) - here).abs().total_cmp(&(x(b) - here).abs()));
        }
        if items.len() < 2 {
            return None;
        }
        let at = items.iter().position(|entity| *entity == focused)?;
        let len = items.len();
        let wrap = axis.is_none_or(plico::FocusAxis::wraps);
        let rtl = (role == Some(WidgetRole::TabList) || axis.is_some_and(plico::FocusAxis::wraps))
            && self
                .reverse
                .get(&container)
                .and_then(|&owner| engine.node(owner))
                .is_some_and(|node| node.style.layout.direction == plico::Direction::Rtl);
        let key = match (rtl, key) {
            (true, "ArrowLeft") => "ArrowRight",
            (true, "ArrowRight") => "ArrowLeft",
            _ => key,
        };
        let next = match key {
            "Home" => 0,
            "End" => len - 1,
            "ArrowRight" | "ArrowDown" if !wrap => (at + 1).min(len - 1),
            "ArrowLeft" | "ArrowUp" if !wrap => at.saturating_sub(1),
            "ArrowRight" | "ArrowDown" => (at + 1) % len,
            "ArrowLeft" | "ArrowUp" => (at + len - 1) % len,
            _ => return None,
        };
        items.get(next).copied()
    }
}
