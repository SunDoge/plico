//! Native event dispatch and interaction invalidation.
use super::{touch_scroll::TouchRoute, *};
use plico_renderer::{GesturePhase, Point, PointerEvent, PointerId, PointerType, WheelDeltaMode};

pub(super) struct ActivationClick {
    entity: Entity,
    pointer: PointerId,
    position: Point,
    time: Duration,
}

enum TreeKeyAction {
    Focus(Entity),
    Toggle(Entity),
    Expand(Entity, bool),
}

impl Adapter {
    pub(super) fn disclose_collection_item(
        engine: &mut Engine,
        item: Entity,
        expanded: Option<bool>,
        recursive: bool,
    ) -> bool {
        let Some(owner) = Self::collection_owner(engine, item) else {
            return false;
        };
        let Some((position, _, _)) = engine
            .node(item)
            .filter(|node| node.kind == Kind::CollectionItem && node.style.expanded.is_some())
            .and_then(|node| node.style.collection_item)
        else {
            return false;
        };
        engine.queue_collection_event(
            owner,
            plico::CollectionEvent::Disclosure {
                index: position.saturating_sub(1),
                expanded,
                recursive,
            },
        );
        true
    }
    pub(super) fn collection_owner(engine: &Engine, entity: Entity) -> Option<Entity> {
        std::iter::successors(engine.parent(entity), |&owner| engine.parent(owner)).find(|&owner| {
            engine
                .node(owner)
                .is_some_and(|node| node.kind == Kind::Collection)
        })
    }

    pub(super) fn context_menu_owner(engine: &Engine, hit: Entity) -> Option<Entity> {
        for entity in std::iter::successors(Some(hit), |&parent| engine.parent(parent)) {
            let node = engine.node(entity)?;
            if engine.has_context_menu(entity) && !node.style.disabled {
                return Some(entity);
            }
            if node.style.table_header_menu
                || (node.kind == Kind::Collection && node.style.table_cell_menu)
            {
                break;
            }
        }
        None
    }

    fn own_context_menu_up(&mut self, engine: &mut Engine, hit: Option<Entity>) -> bool {
        let Some(pressed) = self
            .secondary_pressed
            .filter(|&id| engine.has_context_menu(id))
        else {
            return false;
        };
        self.secondary_pressed = None;
        if Some(pressed) == hit.and_then(|hit| Self::context_menu_owner(engine, hit)) {
            if engine
                .node(pressed)
                .is_some_and(|n| n.style.layout.drawn_context_target)
            {
                self.focus_visible = false;
            }
            engine.queue_secondary_click(pressed);
        }
        true
    }

    pub(super) fn activate_collection_item(
        &mut self,
        engine: &mut Engine,
        entity: Entity,
        modifiers: plico::Modifiers,
        submitted: bool,
    ) -> bool {
        let Some(owner) = Self::collection_owner(engine, entity) else {
            return false;
        };
        let Some((position, _, _)) = engine
            .node(entity)
            .and_then(|node| node.style.collection_item)
        else {
            return false;
        };
        self.focused = Some(owner);
        engine.queue_collection_event(
            owner,
            plico::CollectionEvent::Activate {
                index: position.saturating_sub(1),
                modifiers,
                submitted,
            },
        );
        true
    }

    pub(crate) fn reset_activation_click(&mut self) {
        self.last_activation_click = None;
    }

    pub(super) fn activate_pointer_release(
        &mut self,
        engine: &mut Engine,
        hit: Option<Entity>,
        p: PointerEvent,
    ) {
        let previous = self.last_activation_click.take();
        let Some(entity) = self.pressed.take().filter(|e| Some(*e) == hit) else {
            return;
        };
        let Some(node) = engine.node(entity) else {
            return;
        };
        if let Some(control) = node.label_target {
            let Some(target) = engine
                .node(control)
                .filter(|node| !node.style.disabled && !node.style.checkbox_read_only)
            else {
                return;
            };
            if !self.modal_allows(engine, control) {
                return;
            }
            self.focused = if target.kind.capabilities().contains(Capabilities::FOCUS) {
                Some(control)
            } else {
                self.tab_order.iter().copied().find(|&candidate| {
                    std::iter::successors(engine.parent(candidate), |&parent| engine.parent(parent))
                        .any(|parent| parent == control)
                })
            };
            self.focus_visible = false;
            if matches!(target.kind, Kind::Switch | Kind::Checkbox)
                || target.style.role == Some(plico::WidgetRole::RadioButton)
            {
                engine.queue_click(control);
            }
            return;
        }
        if node.style.layout.tree_disclosure_button {
            let owner = std::iter::successors(engine.parent(entity), |&id| engine.parent(id))
                .find_map(|id| {
                    let row = engine.node(id)?;
                    let open = row.style.expanded?;
                    (row.style.layout.tree_managed_disclosure && !row.style.disabled)
                        .then_some((id, open))
                });
            if let Some((owner, open)) = owner {
                engine.queue_collection_event(owner, plico::CollectionEvent::TreeExpansion(!open));
                engine.queue_click(entity);
            }
            return;
        }
        if node.style.collection_disclosure {
            if let Some(item) =
                std::iter::successors(engine.parent(entity), |&parent| engine.parent(parent)).find(
                    |&parent| {
                        engine
                            .node(parent)
                            .is_some_and(|node| node.kind == Kind::CollectionItem)
                    },
                )
            {
                Self::disclose_collection_item(engine, item, None, p.modifiers.alt());
            }
            return;
        }
        let collection_item = node.kind == Kind::CollectionItem;
        if collection_item || node.style.double_click_activation {
            let now = engine.time().now;
            let double_click = previous.is_some_and(|prior| {
                prior.entity == entity
                    && prior.pointer == p.properties.id
                    && self.multi_click_settings().accepts(
                        prior.position,
                        p.position,
                        now.saturating_sub(prior.time),
                    )
            });
            if !double_click {
                self.last_activation_click = Some(ActivationClick {
                    entity,
                    pointer: p.properties.id,
                    position: p.position,
                    time: now,
                });
            }
            if collection_item {
                let selected = node.style.selected == Some(true) && p.modifiers.is_empty();
                self.collection_rename_click(engine, entity, p.position, selected, double_click);
                self.activate_collection_item(engine, entity, p.modifiers, double_click);
            } else if double_click {
                engine.queue_click(entity);
            }
        } else if node.kind.capabilities().contains(Capabilities::ACTIVATE)
            || (node.kind == Kind::TextInput && node.style.anchor_id.is_some())
        {
            engine.queue_click(entity);
        }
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

    fn focus_items_in(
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
                        && node.kind.capabilities().contains(Capabilities::TAB_STOP)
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
            cursor = self.tree.parent(id);
        }
        group
    }

    fn selection_follows_focus(&self, engine: &Engine, entity: Entity) -> bool {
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

    fn tree_toggle(&self, engine: &Engine, item: Entity) -> Option<Entity> {
        let parent = self.tree.parent(self.nodes.get(&item)?.id)?;
        self.tree.children(parent).ok()?.into_iter().find_map(|id| {
            let entity = *self.reverse.get(&id)?;
            let node = engine.node(entity)?;
            (entity != item
                && !node.style.tab_stop
                && node.kind.capabilities().contains(Capabilities::ACTIVATE))
            .then_some(entity)
        })
    }

    pub(super) fn tree_focus_after_removal(&self, engine: &Engine, item: Entity) -> Option<Entity> {
        let id = self.nodes.get(&item)?.id;
        std::iter::successors(self.tree.parent(id), |&parent| self.tree.parent(parent))
            .filter_map(|group| {
                let retained = self.nodes.get(self.reverse.get(&group)?)?;
                retained
                    .paint_key
                    .style
                    .layout
                    .tree_child_group
                    .then_some(group)
            })
            .find_map(|group| {
                let wrapper = self.tree.parent(group)?;
                self.tree
                    .children(wrapper)
                    .ok()?
                    .into_iter()
                    .find_map(|child| {
                        let entity = *self.reverse.get(&child)?;
                        let node = engine.node(entity)?;
                        (node.style.role == Some(plico::WidgetRole::TreeItem)
                            && node.style.expanded == Some(false)
                            && !node.style.disabled)
                            .then_some(entity)
                    })
            })
    }

    fn tree_key_action(&self, engine: &Engine, key: &str) -> Option<TreeKeyAction> {
        let focused = self.focused?;
        let focused_node = engine.node(focused)?;
        if focused_node.style.role != Some(plico::WidgetRole::TreeItem) {
            return None;
        }
        let (container, role) = self.role_container_of(engine, focused)?;
        if role != plico::WidgetRole::Tree {
            return None;
        }
        let items = self.focus_items_in(engine, container, Some(role));
        let at = items.iter().position(|entity| *entity == focused)?;
        let depth = focused_node.style.tree_depth.unwrap_or(0);
        let focus = |index| items.get(index).copied().map(TreeKeyAction::Focus);
        let toggle = |expanded| {
            if focused_node.style.layout.tree_managed_disclosure {
                Some(TreeKeyAction::Expand(focused, expanded))
            } else {
                self.tree_toggle(engine, focused).map(TreeKeyAction::Toggle)
            }
        };
        let rtl = focused_node.style.layout.direction == plico::Direction::Rtl
            || self
                .reverse
                .get(&container)
                .and_then(|&id| engine.node(id))
                .is_some_and(|node| node.style.layout.direction == plico::Direction::Rtl);
        let (into, out) = if rtl {
            ("ArrowLeft", "ArrowRight")
        } else {
            ("ArrowRight", "ArrowLeft")
        };
        match key {
            "ArrowDown" => focus((at + 1).min(items.len() - 1)),
            "ArrowUp" => focus(at.saturating_sub(1)),
            "Home" => focus(0),
            "End" => focus(items.len() - 1),
            key if key == into => match focused_node.style.expanded {
                Some(false) => toggle(true),
                Some(true) => items
                    .get(at + 1)
                    .filter(|child| {
                        engine
                            .node(**child)
                            .and_then(|node| node.style.tree_depth)
                            .is_some_and(|child_depth| child_depth > depth)
                    })
                    .copied()
                    .map(TreeKeyAction::Focus),
                None => None,
            },
            key if key == out => match focused_node.style.expanded {
                Some(true) => toggle(false),
                _ => items[..at]
                    .iter()
                    .rev()
                    .find(|parent| {
                        engine
                            .node(**parent)
                            .and_then(|node| node.style.tree_depth)
                            .is_some_and(|parent_depth| parent_depth < depth)
                    })
                    .copied()
                    .map(TreeKeyAction::Focus),
            },
            _ => None,
        }
    }

    fn tree_type_select(
        &mut self,
        engine: &Engine,
        key: &str,
        now: std::time::Duration,
    ) -> Option<Entity> {
        let focused = self.focused?;
        if engine.node(focused)?.style.role != Some(plico::WidgetRole::TreeItem) {
            return None;
        }
        let (container, role) = self.role_container_of(engine, focused)?;
        if role != plico::WidgetRole::Tree {
            return None;
        }
        let items = self.focus_items_in(engine, container, Some(role));
        let at = items.iter().position(|entity| *entity == focused)?;
        self.type_select_in(engine, container, &items, Some(at), key, now)
    }

    pub(crate) fn type_select_in(
        &mut self,
        engine: &Engine,
        container: NodeId,
        items: &[Entity],
        at: Option<usize>,
        key: &str,
        now: Duration,
    ) -> Option<Entity> {
        let mut chars = key.chars();
        let typed = chars.next()?.to_lowercase().collect::<String>();
        if chars.next().is_some() || typed.chars().all(char::is_whitespace) {
            return None;
        }
        if self.tree_typeahead.0 != Some(container)
            || now.saturating_sub(self.tree_typeahead.2) > std::time::Duration::from_secs(1)
        {
            self.tree_typeahead.1.clear();
        }
        self.tree_typeahead.0 = Some(container);
        self.tree_typeahead.1.push_str(&typed);
        self.tree_typeahead.2 = now;
        let first = self.tree_typeahead.1.chars().next()?;
        let repeated = self.tree_typeahead.1.chars().all(|ch| ch == first);
        let needle = if repeated {
            first.to_string()
        } else {
            self.tree_typeahead.1.clone()
        };
        let start = at.map_or(0, |at| if repeated { at + 1 } else { at });
        (0..items.len()).find_map(|offset| {
            let entity = items[(start + offset) % items.len()];
            engine
                .accessible_name(entity)
                .filter(|name| name.to_lowercase().starts_with(&needle))
                .map(|_| entity)
        })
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

    fn embedded_focus_key(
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

    fn move_sequential_focus(
        &mut self,
        engine: &Engine,
        backwards: bool,
        exiting: Option<plico::EmbeddedViewKey>,
    ) -> bool {
        let tab_order: Vec<_> = self
            .tab_order
            .iter()
            .copied()
            .filter(|e| self.modal_allows(engine, *e))
            .collect();
        if tab_order.is_empty() {
            return false;
        }
        if let Some(key) = exiting {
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
            let len = tab_order.len();
            let at = self.focused.and_then(|entity| {
                tab_order
                    .iter()
                    .position(|&item| item == entity)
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
                    Self::tab_from_focus_target(engine, entity, &tab_order, backwards)
                });
            self.focused = Some(boundary_next.unwrap_or(tab_order[next]));
            self.enter_inline_links(engine, backwards);
        }
        self.focus_visible = true;
        self.reveal_focus = true;
        true
    }

    // Visual stacking (sticky content, overlays and grips) does not change
    // sequential focus order. Only currently placed nodes take a Tab stop.
    pub(super) fn logical_tab_candidates(&self, engine: &Engine) -> Vec<Entity> {
        let mut candidates = Vec::new();
        let mut pending = vec![engine.root()];
        while let Some(entity) = pending.pop() {
            let Some(node) = engine.node(entity) else {
                continue;
            };
            if !node.style.disabled
                && !node.style.checkbox_read_only
                && node.style.tab_stop
                && (node.kind.capabilities().contains(Capabilities::TAB_STOP)
                    || self.embedded_focus_key(engine, entity).is_some()
                    || engine.text_input_client(entity).is_some()
                    || self.hosted_focus_target == Some(entity)
                    || engine.has_activatable_inline_links(entity))
                && self
                    .backend_id(entity)
                    .is_some_and(|id| self.placed_indices.contains_key(&id))
            {
                candidates.push(entity);
            }
            pending.extend(node.children.iter().rev().copied());
        }
        candidates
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

    fn grouped_menu_trigger(&self, engine: &Engine) -> Option<Entity> {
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

    pub(crate) fn update_hover_regions(&self, engine: &Engine) -> bool {
        engine.update_hover_regions(|entity| {
            self.pointer_position.is_some_and(|(x, y)| {
                self.modal_allows(engine, entity)
                    && self
                        .nodes
                        .get(&entity)
                        .is_some_and(|node| self.visual_contains(node.id, x, y))
            })
        })
    }

    pub(crate) fn update_pointer_regions(&self, engine: &Engine) -> bool {
        engine.update_pointer_regions(|entity| {
            let (x, y) = self.pointer_position?;
            self.pointer_fraction_at(engine, entity, x, y)
        })
    }

    fn pointer_fraction_at(
        &self,
        engine: &Engine,
        entity: Entity,
        x: f64,
        y: f64,
    ) -> Option<[f32; 2]> {
        if !self.modal_allows(engine, entity) {
            return None;
        }
        let node = self.nodes.get(&entity)?;
        let placed = &self.placed[*self.placed_indices.get(&node.id)?];
        let point = self.layout_point(node.id, x, y)?;
        let width = placed.rect[2] - placed.rect[0];
        let height = placed.rect[3] - placed.rect[1];
        if width <= 0. || height <= 0. {
            return None;
        }
        Some([
            ((point.x - f64::from(placed.rect[0])) / f64::from(width)) as f32,
            ((point.y - f64::from(placed.rect[1])) / f64::from(height)) as f32,
        ])
    }

    /// Arrow/Home/End traversal inside a role container such as a tab strip,
    /// radio group, toolbar, tree or menu. Outside such a container the key is
    /// left to the focused control or host.
    fn container_focus_target(&self, engine: &Engine, key: &plico::KeyEvent) -> Option<Entity> {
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

    /// A repaint does not always require evaluating application declarations.
    /// Keep this distinction internal; the public event response still tells
    /// every host when it needs to present another frame.
    pub(crate) fn event_with_invalidation(
        &mut self,
        engine: &mut Engine,
        event: UiEvent,
    ) -> (EventResponse, bool) {
        // A focus change can make the window backend replay a held Tab.
        // Only the original key delivery should move sequential focus.
        if matches!(&event, UiEvent::Key(key) if key.synthetic && key.key == "Tab") {
            return (EventResponse::IGNORED, false);
        }
        self.semantic.get_mut().epoch = self.semantic.get_mut().epoch.wrapping_add(1);
        self.scrollbars.event(&event);
        if self.tooltip_event(engine, &event) {
            return (
                EventResponse {
                    handled: true,
                    request_redraw: true,
                    consume_key_text: true,
                    ..EventResponse::IGNORED
                },
                true,
            );
        }
        if matches!(&event, UiEvent::Key(_))
            || matches!(&event, UiEvent::Pointer(p) if matches!(p.phase, PointerPhase::Down | PointerPhase::Leave | PointerPhase::Cancel))
        {
            self.submenu_aim = None;
        }
        let previous_pointer = self.pointer_position;
        let pointer_down = match &event {
            UiEvent::Pointer(p)
                if p.phase == PointerPhase::Down && p.button == Some(PointerButton::Primary) =>
            {
                Some(p.modifiers)
            }
            _ => None,
        };
        let old_link_focus = self.inline_link_focus_id(engine);
        let mut declare = true;
        let passive_dismissed = self.dismiss_passive_popup(engine, &event);
        let mut response = if passive_dismissed && matches!(&event, UiEvent::Key(_)) {
            EventResponse {
                consume_key_text: true,
                ..EventResponse::handled()
            }
        } else {
            self.event_inner(engine, event, &mut declare)
        };
        if passive_dismissed {
            response.request_redraw = true;
            declare = true;
        }
        self.sync_custom_input_focus(engine);
        if old_link_focus != self.inline_link_focus_id(engine) {
            self.selection_dirty = true;
            response.request_redraw = true;
        }
        if self.keyboard_pressed.is_some() && self.keyboard_pressed != self.focused {
            self.keyboard_pressed = None;
            response.request_redraw = true;
        }
        engine.set_hovered(self.hovered);
        engine.set_pressed(self.pressed.or(self.keyboard_pressed));
        if self.pressed.is_none() || pointer_down.is_some() {
            engine.set_pointer_press(self.pressed.zip(pointer_down));
        }
        engine.set_pointer_position(self.pointer_position);
        if previous_pointer != self.pointer_position && engine.observes_pointer_position() {
            response.request_redraw = true;
            declare = true;
        }
        if self.update_hover_regions(engine) {
            response.request_redraw = true;
            declare = true;
        }
        if self.update_pointer_regions(engine) {
            response.request_redraw = true;
            declare = true;
        }
        if self.scrollbar_pointer_changed(engine) && !response.request_redraw {
            response.request_redraw = true;
            declare = false;
        }
        response.request_redraw |= self.tips.needs_frame(engine.time().now);
        (response, declare)
    }
    pub(super) fn event_inner(
        &mut self,
        engine: &mut Engine,
        event: UiEvent,
        declare: &mut bool,
    ) -> EventResponse {
        match self.touch_scroll_event(engine, &event, declare) {
            TouchRoute::Pass => {}
            TouchRoute::Consumed => return EventResponse::handled(),
            TouchRoute::Resume(down) => {
                let mut down_declare = true;
                let mut press = self.dispatch_event_inner(
                    engine,
                    UiEvent::Pointer(down),
                    &mut down_declare,
                    false,
                );
                *declare = true;
                let release = self.dispatch_event_inner(engine, event, declare, false);
                *declare |= down_declare;
                press.handled |= release.handled;
                press.request_redraw = true;
                press.consume_key_text |= release.consume_key_text;
                press.text_input = release.text_input.or(press.text_input);
                press.clipboard = release.clipboard.or(press.clipboard);
                return press;
            }
        }
        if let UiEvent::Pointer(pointer) = &event
            && pointer.properties.pointer_type == PointerType::Touch
            && !pointer.properties.primary
        {
            *declare = false;
            return EventResponse::IGNORED;
        }
        if self.scroll_fling.is_some()
            && let UiEvent::Pointer(pointer) = event
            && pointer.phase == PointerPhase::Down
            && pointer.button == Some(PointerButton::Primary)
            && pointer.properties.primary
            && pointer.position.x.is_finite()
            && pointer.position.y.is_finite()
        {
            self.scroll_fling = None;
            if self.defer_scroll_touch(engine, pointer, None, true) {
                let point = pointer.position;
                self.pointer_position = Some((point.x, point.y));
                self.reset_activation_click();
                *declare = false;
                return EventResponse::handled();
            }
        }
        self.dispatch_event_inner(engine, event, declare, true)
    }

    fn dispatch_event_inner(
        &mut self,
        engine: &mut Engine,
        mut event: UiEvent,
        declare: &mut bool,
        defer_touch: bool,
    ) -> EventResponse {
        if let UiEvent::NativeDrag(event) = event {
            return self.native_drag_event(engine, event);
        }
        let mut start_native_drag = None;
        if self.collection_drag_event(engine, &event, declare, &mut start_native_drag)
            || self.table_drag_event(engine, &event)
            || self.table_cell_capture_event(engine, &event)
        {
            return EventResponse {
                start_native_drag,
                handled: true,
                request_redraw: true,
                consume_key_text: true,
                ..EventResponse::IGNORED
            };
        }
        if let Some(response) = self.input_pointer_event(engine, &event) {
            return response;
        }
        if self.split_event(engine, &event) {
            return EventResponse {
                handled: true,
                request_redraw: true,
                consume_key_text: true,
                text_input: Some(false),
                ..EventResponse::IGNORED
            };
        }
        if defer_touch
            && let UiEvent::Pointer(pointer) = event
            && self.defer_slider_touch(engine, pointer)
        {
            *declare = false;
            return EventResponse::handled();
        }
        if let UiEvent::Key(key) = &event
            && key.phase == KeyPhase::Down
            && let Some(owner) = self.focused
            && engine.matches_collection_shortcut(owner, key)
            && self.modal_allows(engine, owner)
            && engine.node(owner).is_some_and(|node| !node.style.disabled)
        {
            engine.queue_collection_event(owner, plico::CollectionEvent::Key(key.clone()));
            self.focus_visible = true;
            return EventResponse {
                handled: true,
                request_redraw: true,
                consume_key_text: true,
                ..EventResponse::IGNORED
            };
        }
        if let Some(response) = self.slider_event(engine, &event) {
            return response;
        }
        if let Some(response) = self.modal_event(engine, &event) {
            return response;
        }
        if let UiEvent::Key(key) = &event
            && key.phase == KeyPhase::Down
            && !key.repeat
            && ((key.key == "ContextMenu" && key.modifiers.is_empty())
                || (key.key == "F10" && key.modifiers == plico::Modifiers::SHIFT))
            && let Some(entity) = self
                .focused
                .and_then(|e| Self::context_menu_owner(engine, e))
            && engine
                .node(entity)
                .is_some_and(|n| n.style.layout.drawn_context_target)
        {
            self.focus_visible = true;
            engine.queue_drawn_context_menu_key(entity);
            return EventResponse {
                consume_key_text: true,
                ..EventResponse::handled()
            };
        }
        if let UiEvent::Key(key) = &event
            && key.phase == KeyPhase::Down
            && !key.repeat
            && ((key.key == "ContextMenu" && key.modifiers.is_empty())
                || (key.key == "F10" && key.modifiers == plico::Modifiers::SHIFT))
            && let Some(entity) = self.focused
            && engine
                .input(entity)
                .is_some_and(|(buffer, _)| !buffer.is_composing())
            && self.open_input_menu(engine, entity, None)
        {
            return EventResponse {
                consume_key_text: true,
                ..EventResponse::handled()
            };
        }
        if let UiEvent::Key(key) = &event
            && matches!(key.key.as_str(), " " | "Space")
        {
            let target = self.focused.filter(|entity| {
                engine.node(*entity).is_some_and(|node| {
                    !node.style.disabled && node.style.role == Some(plico::WidgetRole::ToggleButton)
                })
            });
            let handled = match key.phase {
                KeyPhase::Down if target.is_some() && key.modifiers.is_empty() => {
                    if !key.repeat {
                        self.keyboard_pressed = target;
                        self.focus_visible = true;
                    }
                    true
                }
                KeyPhase::Up if self.keyboard_pressed.is_some() => {
                    if let Some(entity) =
                        self.keyboard_pressed.take().filter(|&e| Some(e) == target)
                    {
                        engine.queue_click(entity);
                    }
                    true
                }
                _ => false,
            };
            if handled {
                return EventResponse {
                    handled: true,
                    request_redraw: true,
                    consume_key_text: true,
                    ..EventResponse::IGNORED
                };
            }
        }
        if self.find_shortcut(engine, &event) {
            return EventResponse {
                handled: true,
                request_redraw: true,
                consume_key_text: true,
                ..EventResponse::IGNORED
            };
        }
        if let UiEvent::Key(key) = &event
            && self.scroll_read_only_input(engine, key)
        {
            *declare = false;
            return EventResponse {
                consume_key_text: true,
                text_input: Some(false),
                ..EventResponse::handled()
            };
        }
        if let Some(response) = self
            .custom_input_event(engine, &mut event)
            .or_else(|| self.input_event(engine, &mut event))
        {
            return response;
        }
        if let UiEvent::Key(key) = &event
            && key.phase == KeyPhase::Down
            && self.sidebar_key(engine, key)
        {
            return EventResponse {
                handled: true,
                request_redraw: true,
                consume_key_text: true,
                ..EventResponse::IGNORED
            };
        }
        if let UiEvent::Key(key) = &event
            && key.phase == KeyPhase::Down
            && let Some(owner) = self.focused
            && let Some(node) = engine.node(owner)
            && node.kind == Kind::Collection
            && engine.collection_shortcuts(owner).is_none()
            && !node.style.disabled
            && !node.style.sidebar_owner
        {
            let style = node.style;
            if !self.collection_editors.is_empty() && self.collection_rename_key(engine, owner, key)
            {
                return EventResponse {
                    handled: true,
                    request_redraw: true,
                    consume_key_text: true,
                    ..EventResponse::IGNORED
                };
            }
            let navigation = matches!(key.key.as_str(), "ArrowUp" | "ArrowDown")
                || ((style.role != Some(plico::WidgetRole::Table) || style.table_cell_select)
                    && matches!(key.key.as_str(), "ArrowLeft" | "ArrowRight"));
            let plain = key.modifiers.is_empty();
            let all = if cfg!(target_os = "macos") {
                plico::Modifiers::ALT
            } else {
                plico::Modifiers::SHIFT
            };
            let disclosure_key = style.role == Some(plico::WidgetRole::Tree)
                && matches!(key.key.as_str(), "ArrowLeft" | "ArrowRight");
            let recursive = disclosure_key && key.modifiers == all;
            let search = style.collection_search
                && (plain || key.modifiers == plico::Modifiers::SHIFT)
                && key.key.chars().count() == 1
                && key.key.chars().all(|ch| !ch.is_control());
            let select_all = style.collection_multi
                && key.modifiers.primary_shortcut()
                && !key.modifiers.shift()
                && key.key_without_modifiers.eq_ignore_ascii_case("a");
            if recursive
                || navigation
                    && (plain
                        || !disclosure_key
                            && style.collection_multi
                            && key.modifiers == plico::Modifiers::SHIFT)
                || plain && matches!(key.key.as_str(), "Home" | "End" | "Enter")
                || search
                || select_all
            {
                engine.queue_collection_event(owner, plico::CollectionEvent::Key(key.clone()));
                self.focus_visible = true;
                return EventResponse {
                    handled: true,
                    request_redraw: true,
                    consume_key_text: true,
                    ..EventResponse::IGNORED
                };
            }
        }
        let had_focus = self.focused.is_some();
        if let Some(response) = self.selection_event(engine, &event) {
            // Read-only selection is backend presentation state. Losing an
            // input focus can still require the application's normal settlement.
            *declare = had_focus || engine.has_inline_link_activations();
            return response;
        }
        let old_focus = self.focused;
        let mut handled = false;
        let mut tab_direction = None;
        match event {
            UiEvent::Pointer(p) => {
                use plico_renderer::scrollbar::{self, ScrollAxis, ScrollbarPart};
                // Persistent input snapshot for declaration-time queries;
                // pointer movement outside any control still redeclares.
                let previous_position = self.pointer_position;
                self.pointer_position = match p.phase {
                    PointerPhase::Leave | PointerPhase::Cancel => None,
                    _ => Some((p.position.x, p.position.y)),
                };
                let scrollbar_hit = if p.phase == PointerPhase::Down
                    && p.button == Some(PointerButton::Primary)
                {
                    let hit_at = |index: usize| {
                        let node = &self.placed[index];
                        if !self.modal_allows(engine, self.reverse[&node.node_id]) {
                            return None;
                        }
                        if !self.visual_contains(node.node_id, p.position.x, p.position.y) {
                            return None;
                        }
                        let point = self.layout_point(node.node_id, p.position.x, p.position.y)?;
                        scrollbar::hit(node, point).map(|hit| (node.node_id, hit.axis, hit.part))
                    };
                    let input = (!self.input_align_indices.is_empty())
                        .then(|| self.hit(engine, p.position.x, p.position.y))
                        .flatten()
                        .and_then(|entity| self.backend_id(entity))
                        .filter(|&id| self.input_scrollbar(id).is_some())
                        .and_then(|id| self.placed_indices.get(&id).copied())
                        .and_then(hit_at);
                    input.or_else(|| {
                        self.scroll_indices
                            .iter()
                            .rev()
                            .find_map(|&index| hit_at(index))
                    })
                } else {
                    None
                };
                if let Some((id, axis, part)) = scrollbar_hit {
                    let dimension = usize::from(axis == ScrollAxis::Vertical);
                    *declare = false;
                    self.tracked_scroll_motions.remove(&id);
                    let input = self.input_scrollbar(id);
                    let node = &self.placed[self.placed_indices[&id]];
                    if part == ScrollbarPart::Thumb {
                        if let Some(entity) = input {
                            self.input_scroll_motions.remove(&entity);
                        }
                        self.scroll_motions.remove(&(id, dimension));
                        self.scrollbar_drag = self
                            .layout_point(id, p.position.x, p.position.y)
                            .map(|point| {
                                let start = [point.x, point.y][dimension];
                                (id, axis, start, node.scroll.offset[dimension])
                            });
                    } else if let Some(entity) = input {
                        let page =
                            (node.scroll.port[dimension + 2] - node.scroll.port[dimension]) * 0.9;
                        let offset = if part == ScrollbarPart::TrackBefore {
                            -page
                        } else {
                            page
                        };
                        self.scroll_input_to(
                            entity,
                            dimension,
                            node.scroll.offset[dimension] + offset,
                        );
                    } else {
                        let direction = if part == ScrollbarPart::TrackBefore {
                            -1.
                        } else {
                            1.
                        };
                        let from = self
                            .scroll_motions
                            .get(&(id, dimension))
                            .map_or(node.scroll.offset[dimension], |motion| motion.target);
                        let at = (from
                            + direction
                                * (node.scroll.port[dimension + 2] - node.scroll.port[dimension])
                                * 0.9)
                            .clamp(0., node.scroll.range[dimension]);
                        let snap = self.snap_destination(
                            engine,
                            self.placed_indices[&id],
                            dimension,
                            at,
                            Some(from),
                        );
                        let next = snap.map_or(at, |point| point.offset);
                        let smooth = self.smooth_scroll_enabled;
                        *declare = engine.observes_scroll_axis(self.reverse[&id], dimension)
                            && !smooth
                            && next != node.scroll.offset[dimension];
                        if let Some(point) = snap {
                            if next != from {
                                self.apply_snap(id, dimension, point, smooth, engine.time().now);
                            }
                        } else {
                            self.scroll_to(id, dimension, next, smooth, engine.time().now);
                        }
                    }
                    self.pressed = None;
                    self.hovered = None;
                    if input.is_some() {
                        self.scrollbars.reveal(id, engine.time().now);
                    } else {
                        self.scroll_dirty = true;
                    }
                    return EventResponse {
                        handled: true,
                        request_redraw: true,
                        ..EventResponse::IGNORED
                    };
                }
                if let Some((id, axis, start, offset)) = self.scrollbar_drag {
                    let dimension = usize::from(axis == ScrollAxis::Vertical);
                    *declare = false;
                    if p.phase == PointerPhase::Move
                        && let Some(&index) = self.placed_indices.get(&id)
                    {
                        let node = &self.placed[index];
                        let local = self
                            .layout_point(id, p.position.x, p.position.y)
                            .map_or(start, |point| [point.x, point.y][dimension]);
                        let delta = (local - start) * scrollbar::drag_ratio(node, axis);
                        let next = (offset + delta as f32).clamp(0., node.scroll.range[dimension]);
                        if let Some(entity) = self.input_scrollbar(id) {
                            if self.modal_allows(engine, entity)
                                && engine.node(entity).is_some_and(|node| !node.style.disabled)
                            {
                                self.scroll_input_to(entity, dimension, next);
                                self.scrollbars.reveal(id, engine.time().now);
                            } else {
                                self.scrollbar_drag = None;
                            }
                        } else {
                            *declare = next != node.scroll.offset[dimension]
                                && engine.observes_scroll_axis(self.reverse[&id], dimension);
                            self.scroll_to(id, dimension, next, false, engine.time().now);
                        }
                        return EventResponse {
                            handled: true,
                            request_redraw: true,
                            ..EventResponse::IGNORED
                        };
                    }
                    if matches!(p.phase, PointerPhase::Up | PointerPhase::Cancel) {
                        self.scrollbar_drag = None;
                        if self.input_scrollbar(id).is_some() {
                            self.scrollbars.reveal(id, engine.time().now);
                        } else {
                            if p.phase == PointerPhase::Up {
                                self.schedule_scroll_snap(engine, id, dimension);
                            }
                            self.scroll_dirty = true;
                        }
                        return EventResponse {
                            handled: true,
                            request_redraw: true,
                            ..EventResponse::IGNORED
                        };
                    }
                }
                let hit = if p.button == Some(PointerButton::Secondary) {
                    self.hit_secondary(engine, p.position.x, p.position.y)
                } else {
                    self.hit(engine, p.position.x, p.position.y)
                };
                if p.phase == PointerPhase::Down
                    && matches!(
                        p.button,
                        Some(PointerButton::Primary | PointerButton::Secondary)
                    )
                    && self.table_cell_pointer_down(engine, hit, p)
                {
                    return EventResponse {
                        handled: true,
                        request_redraw: true,
                        ..EventResponse::IGNORED
                    };
                }
                if cfg!(target_os = "macos")
                    && p.phase == PointerPhase::Down
                    && p.button == Some(PointerButton::Primary)
                    && p.modifiers == plico::Modifiers::CONTROL
                    && let Some(owner) = self
                        .hit_secondary(engine, p.position.x, p.position.y)
                        .and_then(|hit| Self::context_menu_owner(engine, hit))
                    && engine
                        .node(owner)
                        .is_some_and(|n| n.style.layout.drawn_context_target)
                {
                    self.focus_visible = false;
                    self.pressed = None;
                    engine.queue_secondary_click(owner);
                    return EventResponse::handled();
                }
                if p.phase == PointerPhase::Down
                    && (p.button == Some(PointerButton::Secondary)
                        || (cfg!(target_os = "macos")
                            && p.button == Some(PointerButton::Primary)
                            && p.modifiers == plico::Modifiers::CONTROL))
                    && let Some(entity) = hit
                    && Self::context_menu_owner(engine, entity).is_none()
                    && self.open_input_menu(engine, entity, Some(p.position))
                {
                    self.pressed = None;
                    self.remember_roving_focus(engine);
                    return EventResponse {
                        text_input: Some(Self::input_takes_text(engine, entity)),
                        ..EventResponse::handled()
                    };
                }
                if p.button == Some(PointerButton::Secondary) {
                    let surface =
                        if p.phase == PointerPhase::Down && !self.selectable_nodes.is_empty() {
                            self.hit_surface(engine, p.position)
                        } else {
                            None
                        };
                    if self.selection_menu_pointer(engine, p, hit, surface) {
                        *declare = old_focus != self.focused;
                        return EventResponse {
                            handled: true,
                            request_redraw: true,
                            text_input: Some(false),
                            ..EventResponse::IGNORED
                        };
                    }
                }
                if self.drawn_menu_start(engine).is_some()
                    && matches!(
                        p.phase,
                        PointerPhase::Move
                            | PointerPhase::Enter
                            | PointerPhase::Down
                            | PointerPhase::Up
                    )
                    && let Some(row) = self
                        .hit_surface(engine, p.position)
                        .and_then(|id| self.unavailable_menu_row(engine, id))
                {
                    if matches!(p.phase, PointerPhase::Move | PointerPhase::Enter)
                        && self.delay_submenu_hover(engine, Some(row), previous_position)
                    {
                        return EventResponse::handled();
                    }
                    self.submenu_aim = None;
                    self.pressed = None;
                    self.hover_unavailable_menu_row(engine, row);
                    return EventResponse::handled();
                }
                match p.phase {
                    PointerPhase::Down if p.button == Some(PointerButton::Primary) => {
                        self.table_cell_click = None;
                        self.hovered = hit;
                        self.pressed = hit;
                        if let Some(option) = hit.filter(|&e| self.is_select_option(engine, e)) {
                            self.highlight_select(Some(option));
                        }
                        if (defer_touch || p.properties.pointer_type != PointerType::Touch)
                            && self.arm_collection_drag(engine, hit, p)
                        {
                            self.pressed = None;
                            self.hovered = None;
                            return EventResponse {
                                handled: true,
                                request_redraw: true,
                                ..EventResponse::IGNORED
                            };
                        }
                        if defer_touch && self.defer_scroll_touch(engine, p, hit, false) {
                            *declare = false;
                            return EventResponse::handled();
                        }
                        if let Some(entity) = hit
                            && let Some(node) = engine.node(entity)
                            && (node.style.native_menu_trigger
                                || node.style.layout.menu_on_press
                                || (node.style.role == Some(plico::WidgetRole::MenuButton)
                                    && node.style.anchor_id.is_some()))
                        {
                            self.pressed = None;
                            if !node.style.pointer_keeps_focus {
                                self.focused = Some(entity);
                                self.remember_roving_focus(engine);
                            }
                            self.focus_visible = false;
                            if let Some((buffer, _)) = old_focus
                                .filter(|&old| Some(old) != self.focused)
                                .and_then(|old| engine.input(old))
                                && buffer.is_composing()
                            {
                                buffer.edit(plico::InputEdit::ClearPreedit);
                            }
                            engine.queue_click(entity);
                            return EventResponse {
                                text_input: Some(self.focused.is_some_and(|focused| {
                                    Self::input_takes_text(engine, focused)
                                })),
                                ..EventResponse::handled()
                            };
                        }
                        self.arm_table_drag(engine, hit, p);
                        if self.select_owner(engine).is_none()
                            && !hit.and_then(|e| engine.node(e)).is_some_and(|n| {
                                n.style.pointer_keeps_focus || n.label_target.is_some()
                            })
                        {
                            self.focused = hit.and_then(|entity| {
                                if engine.node(entity).is_some_and(|node| {
                                    node.kind == Kind::CollectionItem
                                        || matches!(
                                            node.style.table_column_control,
                                            Some((_, plico::TableColumnControl::Header { .. })),
                                        )
                                }) {
                                    Self::collection_owner(engine, entity)
                                } else {
                                    Self::field_focus_editor(engine, entity)
                                        .or_else(|| {
                                            let child = engine.node(entity)?;
                                            if child.style.tab_stop || !child.style.semantic_hidden
                                            {
                                                return None;
                                            }
                                            engine.parent(entity).filter(|parent| {
                                                engine.node(*parent).is_some_and(|node| {
                                                    node.kind == Kind::ValueControl
                                                })
                                            })
                                        })
                                        .or_else(|| Self::sidebar_owner(engine, entity))
                                        .or(Some(entity))
                                }
                            });
                            self.focus_visible = false;
                        }
                        self.input_pointer(engine, hit, p);
                        handled = true;
                    }
                    PointerPhase::Up if p.button == Some(PointerButton::Primary) => {
                        self.hovered = hit;
                        if let Some(owner) = self.pressed
                            && engine.node(owner).is_some_and(|node| {
                                node.style.tracks_pointer_drag && !node.style.disabled
                            })
                            && let Some(position) =
                                self.pointer_fraction_at(engine, owner, p.position.x, p.position.y)
                        {
                            engine.queue_pointer_release(owner, position);
                        }
                        self.activate_pointer_release(engine, hit, p);
                        handled = true;
                    }
                    PointerPhase::Down if p.button == Some(PointerButton::Secondary) => {
                        self.last_activation_click = None;
                        self.hovered = hit;
                        self.secondary_pressed = hit
                            .and_then(|hit| Self::context_menu_owner(engine, hit))
                            .or(hit);
                        handled = true;
                    }
                    PointerPhase::Up if p.button == Some(PointerButton::Secondary) => {
                        self.hovered = hit;
                        if !self.own_context_menu_up(engine, hit)
                            && !self.table_header_secondary_up(engine, hit)
                            && !self.table_cell_secondary_up(engine, hit, p.position)
                            && let Some(e) =
                                self.secondary_pressed.take().filter(|e| Some(*e) == hit)
                            && engine.node(e).is_some_and(|n| {
                                n.kind.capabilities().contains(Capabilities::ACTIVATE)
                            })
                        {
                            engine.queue_secondary_click(e);
                        }
                        handled = true;
                    }
                    PointerPhase::Cancel | PointerPhase::Leave => {
                        self.last_activation_click = None;
                        self.secondary_pressed = None;
                        self.pressed = None;
                        self.hovered = None;
                        handled = true;
                    }
                    PointerPhase::Move | PointerPhase::Enter
                        if self.hovered != hit || previous_position != self.pointer_position =>
                    {
                        if self.delay_submenu_hover(engine, hit, previous_position) {
                            return EventResponse::handled();
                        }
                        handled = self.hovered != hit;
                        self.hovered = hit;
                        if let Some(option) = hit.filter(|&e| self.is_select_option(engine, e)) {
                            if previous_position != self.pointer_position
                                && self.select_highlight != Some(option)
                            {
                                self.highlight_select(Some(option));
                                handled = true;
                            }
                        } else if hit.and_then(|e| engine.node(e)).is_some_and(|n| {
                            !n.style.pointer_keeps_focus
                                && matches!(
                                    n.style.role,
                                    Some(
                                        plico::WidgetRole::Option
                                            | plico::WidgetRole::MenuItem
                                            | plico::WidgetRole::MenuItemCheckBox
                                            | plico::WidgetRole::MenuItemRadio
                                    )
                                )
                        }) {
                            self.focused = hit;
                            self.focus_visible = false;
                            if let Some(hit) = hit {
                                handled |= self.submenu_hover(engine, hit);
                            }
                        }
                    }
                    _ => {}
                }
            }
            UiEvent::Wheel(w) if w.delta_x.is_finite() && w.delta_y.is_finite() => {
                let moving = w.delta_x != 0. || w.delta_y != 0.;
                // A precise contact can arrive before the platform has a
                // delta. Trailing zero-delta notifications do not take over a glide.
                if !moving
                    && (w.delta_mode != WheelDeltaMode::Pixel
                        || !matches!(w.phase, GesturePhase::Started | GesturePhase::Changed))
                {
                    *declare = false;
                    return EventResponse::IGNORED;
                }
                if moving {
                    self.scroll_fling = None;
                    self.clear_scroll_elastic();
                }
                // Plain wheel scrolling changes host geometry. Observers only
                // need declarations when the actual offset changes, not when
                // a smooth-scroll destination is retargeted.
                *declare = false;
                let start = self.scroll_start_at(engine, w.position);
                let mut remaining =
                    [w.delta_x, w.delta_y].map(|value| value.clamp(-1.0e6, 1.0e6) as f32);
                let input = if remaining == [0.; 2] {
                    None
                } else {
                    self.input_scroll_at(engine, w.position)
                };
                let input_horizontal =
                    input.is_some_and(|entity| self.input_scrolls_sideways(entity));
                let shifted = w.modifiers.shift() && remaining[0] == 0.;
                let mut pan = None;
                let mut native_horizontal = false;
                let mut cursor = if remaining[0] != 0. || shifted {
                    start
                } else {
                    None
                };
                while let Some(index) = cursor {
                    let node = &self.placed[index];
                    let owner = self.reverse[&node.node_id];
                    if engine.observes_horizontal_pan(owner) {
                        pan = Some(owner);
                        break;
                    }
                    if node.scroll.range[0] > 0. {
                        native_horizontal = true;
                        break;
                    }
                    cursor = node
                        .parent_node_id
                        .and_then(|id| self.placed_indices.get(&id).copied());
                }
                if shifted
                    && (input_horizontal
                        || pan.is_some()
                        || w.delta_mode == WheelDeltaMode::Line && native_horizontal)
                {
                    remaining.swap(0, 1);
                }
                if let Some(entity) = input {
                    let moved = self.scroll_input(entity, remaining);
                    for (remaining, moved) in remaining.iter_mut().zip(moved) {
                        *remaining -= moved;
                        handled |= moved != 0.;
                    }
                }
                if let Some(pan) = pan
                    && remaining[0] != 0.
                {
                    engine.queue_horizontal_pan(pan, w.position.x as f32, remaining[0]);
                    remaining[0] = 0.;
                    handled = true;
                    *declare = true;
                }
                if let Some(start) = start
                    && (!handled || remaining != [0.; 2])
                {
                    let smooth = w.delta_mode == WheelDeltaMode::Line && self.smooth_scroll_enabled;
                    let (scroll_handled, scroll_declare) = self.scroll_chain(
                        engine,
                        start,
                        remaining,
                        smooth,
                        w.delta_mode == WheelDeltaMode::Line,
                    );
                    handled |= scroll_handled;
                    *declare |= scroll_declare;
                }
            }
            UiEvent::Focus(false) => {
                self.last_activation_click = None;
                self.secondary_pressed = None;
                self.blurred_focus = self.focused;
                self.scrollbar_drag = None;
                for key in self.scroll_motions.keys() {
                    if let Some(rest) = self.scroll_snap_rest.get_mut(key) {
                        *rest = None;
                    }
                }
                self.scroll_motions.clear();
                self.tracked_scroll_motions.clear();
                self.scroll_snap_quiet.clear();
                self.scroll_fling = None;
                self.clear_scroll_elastic();
                self.scroll_dirty = true;
                self.focused = None;
                self.pressed = None;
                handled = true;
            }
            UiEvent::Focus(true) => {
                if self.focused.is_none() {
                    self.focused = self.blurred_focus.take().filter(|e| {
                        self.modal_allows(engine, *e)
                            && engine.node(*e).is_some_and(|n| {
                                (n.kind.capabilities().contains(Capabilities::FOCUS)
                                    || n.style.layout.focus_target)
                                    && !n.style.disabled
                            })
                    });
                    self.reveal_focus = true;
                    handled = self.focused.is_some();
                }
            }
            UiEvent::EmbeddedViewTabExit(exit) => {
                handled = self.move_sequential_focus(engine, exit.backwards, Some(exit.key));
                tab_direction = handled.then_some(exit.backwards);
            }
            UiEvent::Key(k) if k.phase == KeyPhase::Down => {
                if k.key == "Tab" && self.move_sequential_focus(engine, k.modifiers.shift(), None) {
                    tab_direction = Some(k.modifiers.shift());
                    handled = true;
                } else if k.key == "ArrowDown"
                    && k.modifiers == plico::Modifiers::ALT
                    && let Some(trigger) = self.grouped_menu_trigger(engine)
                {
                    self.focused = Some(trigger);
                    self.focus_visible = true;
                    if engine
                        .node(trigger)
                        .is_some_and(|n| n.style.native_menu_trigger)
                    {
                        engine.queue_menu_keyboard_click(trigger, plico::MenuKeyboardFocus::First);
                    } else {
                        engine.queue_click(trigger);
                    }
                    handled = true;
                } else if k.modifiers.is_empty()
                    && matches!(
                        k.key.as_str(),
                        "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End"
                    )
                    && let Some(action) = self.tree_key_action(engine, k.key.as_str())
                {
                    match action {
                        TreeKeyAction::Focus(entity) => {
                            if self.focused != Some(entity)
                                && self.selection_follows_focus(engine, entity)
                            {
                                engine.queue_click(entity);
                            }
                            self.focused = Some(entity);
                            self.reveal_focus = true;
                        }
                        TreeKeyAction::Toggle(entity) => engine.queue_click(entity),
                        TreeKeyAction::Expand(entity, open) => {
                            engine.queue_collection_event(
                                entity,
                                plico::CollectionEvent::TreeExpansion(open),
                            );
                        }
                    }
                    self.focus_visible = true;
                    handled = true;
                } else if (k.modifiers.is_empty() || k.modifiers == plico::Modifiers::SHIFT)
                    && let Some(next) =
                        self.tree_type_select(engine, k.key.as_str(), engine.time().now)
                {
                    if self.focused != Some(next) && self.selection_follows_focus(engine, next) {
                        engine.queue_click(next);
                    }
                    self.focused = Some(next);
                    self.focus_visible = true;
                    self.reveal_focus = true;
                    handled = true;
                } else if matches!(
                    k.key.as_str(),
                    "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End"
                ) && let Some(next) = self.container_focus_target(engine, &k)
                {
                    if self.focused != Some(next) && self.selection_follows_focus(engine, next) {
                        engine.queue_click(next);
                    }
                    self.focused = Some(next);
                    self.focus_visible = true;
                    self.reveal_focus = true;
                    handled = true;
                } else if matches!(k.key.as_str(), "ArrowDown" | "ArrowUp")
                    && let Some(e) = self.focused
                    && engine.node(e).is_some_and(|n| {
                        !n.style.disabled
                            && (n.style.anchor_id.is_some() || n.style.native_menu_trigger)
                            && n.style.expanded == Some(false)
                    })
                {
                    if engine.node(e).is_some_and(|n| n.style.native_menu_trigger) {
                        let focus = if k.key == "ArrowUp" {
                            plico::MenuKeyboardFocus::Last
                        } else {
                            plico::MenuKeyboardFocus::First
                        };
                        engine.queue_menu_keyboard_click(e, focus);
                    } else {
                        self.popup_open_last = (k.key == "ArrowUp").then_some(e);
                        engine.queue_click(e);
                    }
                    handled = true;
                } else if matches!(k.key.as_str(), "Enter" | " " | "Space")
                    && !k.repeat
                    && let Some(e) = self.focused
                    && engine.node(e).is_some_and(|n| {
                        !n.style.disabled
                            && !n.style.checkbox_read_only
                            && n.kind.capabilities().contains(Capabilities::ACTIVATE)
                            && (n.style.role != Some(plico::WidgetRole::Link)
                                || k.key == "Enter" && k.modifiers.is_empty())
                            && (n.style.role != Some(plico::WidgetRole::ToggleButton)
                                || k.key == "Enter" && k.modifiers.is_empty())
                            && (!n.style.double_click_activation
                                || k.key == "Enter" && k.modifiers.is_empty())
                    })
                {
                    self.focus_visible = true;
                    if engine.node(e).is_some_and(|n| n.style.native_menu_trigger) {
                        engine.queue_menu_keyboard_click(e, plico::MenuKeyboardFocus::First);
                    } else {
                        engine.queue_click(e);
                    }
                    handled = true;
                } else {
                    handled = self.scroll_snap_key(engine, &k);
                }
            }
            _ => {}
        }
        if old_focus != self.focused {
            self.remember_roving_focus(engine);
        }
        if old_focus != self.focused
            && let Some((buffer, _)) = old_focus.and_then(|e| engine.input(e))
        {
            buffer.edit(plico::InputEdit::ClearPreedit);
        }
        EventResponse {
            handled,
            request_redraw: handled,
            text_input: Some(
                self.focused
                    .is_some_and(|e| Self::input_enables_ime(engine, e)),
            ),
            embedded_view_focus: tab_direction.and_then(|backwards| {
                Some(plico_renderer::platform::EmbeddedViewFocus {
                    key: self.embedded_focus_key(engine, self.focused?)?,
                    backwards,
                })
            }),
            ..EventResponse::IGNORED
        }
    }
}
