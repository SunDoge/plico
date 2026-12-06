//! Native event dispatch and interaction invalidation.
use super::{touch_scroll::TouchRoute, *};
use plico_renderer::scrollbar::{self, ScrollAxis, ScrollbarPart};
use plico_renderer::{GesturePhase, Point, PointerEvent, PointerId, PointerType, WheelDeltaMode};

pub(super) struct ActivationClick {
    entity: Entity,
    pointer: PointerId,
    pointer_type: PointerType,
    position: Point,
    time: Duration,
}

enum TreeKeyAction {
    Focus(Entity),
    Toggle(Entity),
    Expand(Entity, bool),
}

impl Adapter {
    pub(crate) fn focused_escape_scope(&self, engine: &Engine) -> Option<Entity> {
        self.focused.and_then(|focused| {
            std::iter::successors(Some(focused), |&e| engine.parent(e)).find(|&e| {
                engine
                    .node(e)
                    .is_some_and(|n| n.style.dismiss_on_focused_escape && !n.style.disabled)
            })
        })
    }

    pub(super) fn scrollbar_at(
        &self,
        engine: &Engine,
        point: Point,
    ) -> Option<(NodeId, ScrollAxis, ScrollbarPart)> {
        let hit_bar = |node: &PlacedNode| {
            let point = self.layout_point(node.node_id, point.x, point.y)?;
            scrollbar::hit(node, point).map(|hit| (node.node_id, hit.axis, hit.part))
        };
        let input = (!self.input_align_indices.is_empty())
            .then(|| self.hit(engine, point.x, point.y))
            .flatten()
            .and_then(|entity| self.backend_id(entity))
            .filter(|&id| self.input_scrollbar(id).is_some())
            .and_then(|id| self.placed_indices.get(&id))
            .map(|&index| &self.placed[index])
            .filter(|node| {
                self.modal_allows(engine, self.reverse[&node.node_id])
                    && self.visual_contains_node(node, point.x, point.y)
            })
            .and_then(hit_bar);
        input.or_else(|| self.find_scroll_port_at(engine, point, |_, node| hit_bar(node)))
    }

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

    pub(crate) fn context_menu_owner(engine: &Engine, hit: Entity) -> Option<Entity> {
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
            self.queue_owned_secondary_click(engine, pressed);
        }
        true
    }

    fn queue_owned_secondary_click(&mut self, engine: &mut Engine, owner: Entity) {
        if engine
            .node(owner)
            .is_some_and(|node| node.style.layout.drawn_context_target)
        {
            self.focus_visible = false;
            // The closed menu does not observe its anchor on idle frames.
            let bounds = self.backend_id(owner).and_then(|id| self.visual_bounds(id));
            engine.set_presentation_bounds(owner, bounds);
        }
        engine.queue_secondary_click(owner);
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
            self.focused = if target.capabilities().contains(Capabilities::FOCUS)
                || target.style.layout.focus_target
            {
                Some(control)
            } else {
                self.group_caption_focus(engine, control)
            };
            self.focus_visible = false;
            if matches!(target.kind, Kind::Switch | Kind::Checkbox)
                || matches!(
                    target.style.role,
                    Some(
                        plico::WidgetRole::CheckBox
                            | plico::WidgetRole::Switch
                            | plico::WidgetRole::ToggleButton
                            | plico::WidgetRole::RadioButton
                    )
                )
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
        if collection_item
            || node.style.double_click_activation
            || node.style.gesture_input.is_some()
        {
            let now = engine.time().now;
            let double_click = previous.is_some_and(|prior| {
                prior.entity == entity
                    && prior.pointer_type == p.properties.pointer_type
                    && (prior.pointer == p.properties.id
                        || p.properties.primary && prior.pointer_type == PointerType::Touch)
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
                    pointer_type: p.properties.pointer_type,
                    position: p.position,
                    time: now,
                });
            }
            if collection_item {
                let selected = node.style.selected == Some(true) && p.modifiers.is_empty();
                self.collection_rename_click(engine, entity, p.position, selected, double_click);
                self.activate_collection_item(engine, entity, p.modifiers, double_click);
            } else if double_click && node.style.gesture_input.is_some() {
                if let Some(point) = self.gesture_point(entity, p.position) {
                    engine.queue_gesture(entity, plico::GestureInput::DoubleTap { point });
                }
            } else if double_click {
                engine.queue_click(entity);
            } else if node.style.double_click_activation
                && node.style.role == Some(plico::WidgetRole::Label)
                && let Some(owner) = engine.parent(entity)
            {
                let receiver = std::iter::successors(Some(owner), |&id| engine.parent(id))
                    .take_while(|&id| self.modal_allows(engine, id))
                    .find(|&id| {
                        engine.node(id).is_some_and(|n| {
                            n.kind != Kind::Overlay
                                && n.capabilities().contains(Capabilities::ACTIVATE)
                        })
                    })
                    .unwrap_or(owner);
                if engine.node(receiver).is_some_and(|n| !n.style.disabled) {
                    engine.queue_click(receiver);
                }
            }
        } else if node.capabilities().contains(Capabilities::ACTIVATE)
            || (node.kind == Kind::TextInput && node.style.anchor_id.is_some())
        {
            engine.queue_click(entity);
        }
    }

    fn tree_toggle(&self, engine: &Engine, item: Entity) -> Option<Entity> {
        let parent = self.tree.parent(self.nodes.get(&item)?.id)?;
        self.tree.children(parent).ok()?.into_iter().find_map(|id| {
            let entity = *self.reverse.get(&id)?;
            let node = engine.node(entity)?;
            (entity != item
                && !node.style.tab_stop
                && node.capabilities().contains(Capabilities::ACTIVATE))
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
        if self.typeahead.0 != Some(container) {
            self.typeahead = (Some(container), Default::default());
        }
        self.typeahead
            .1
            .find(key, now, at, items.len(), |i, prefix| {
                engine
                    .accessible_name(items[i])
                    .is_some_and(|name| name.to_lowercase().starts_with(prefix))
            })
            .map(|i| items[i])
    }

    pub(crate) fn update_hover_regions(&self, engine: &Engine) -> bool {
        let count = engine.hover_region_count();
        if count == 0 {
            return false;
        }
        let Some((x, y)) = self.pointer_position else {
            return engine.update_hover_regions_from_hits(|_| {});
        };
        if count >= 32 {
            return engine.update_hover_regions_from_hits(|record| {
                // Geometric hover can include multiple overlapping nodes,
                // including passive ones. Visit every hit in paint order.
                self.find_visual_at::<()>(Point { x, y }, |node| {
                    if let Some(&entity) = self.reverse.get(&node.node_id)
                        && self.modal_allows(engine, entity)
                    {
                        record(entity);
                    }
                    None
                });
            });
        }
        self.update_hover_regions_direct(engine, x, y)
    }

    pub(in crate::adapter) fn update_hover_regions_direct(
        &self,
        engine: &Engine,
        x: f64,
        y: f64,
    ) -> bool {
        engine.update_hover_regions(|entity| {
            self.modal_allows(engine, entity)
                && self
                    .nodes
                    .get(&entity)
                    .is_some_and(|node| self.visual_contains(node.id, x, y))
        })
    }

    pub(crate) fn update_pointer_regions(&self, engine: &Engine) -> bool {
        engine.update_pointer_regions(|entity| {
            let (x, y) = self.pointer_position?;
            self.pointer_fraction_at(engine, entity, x, y)
        })
    }

    pub(in crate::adapter) fn pointer_fraction_at(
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
        let mut picker_hover_left = false;
        if let Some(result) = self.picker_event(engine, &event, &mut picker_hover_left) {
            return result;
        }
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
        let previous_owner = self.pressed;
        let drag_event = match &event {
            UiEvent::Pointer(p) if p.properties.primary => Some((p.phase, p.position)),
            _ => None,
        };
        let pointer_down = match &event {
            UiEvent::Pointer(p)
                if p.phase == PointerPhase::Down && p.button == Some(PointerButton::Primary) =>
            {
                Some((p.modifiers, p.position))
            }
            _ => None,
        };
        let old_link_focus = self.inline_link_focus_id(engine);
        let mut declare = true;
        let passive_dismissed = self.dismiss_passive_popup(engine, &event);
        let menu_dismissal = self.dismiss_menu_for_press(engine, &event);
        let mut response = if matches!(menu_dismissal, Some(crate::modal::MenuDismissal::OnOpener))
            || passive_dismissed && matches!(&event, UiEvent::Key(_))
        {
            EventResponse {
                consume_key_text: true,
                ..EventResponse::handled()
            }
        } else {
            self.event_inner(engine, event, &mut declare)
        };
        if passive_dismissed || menu_dismissal.is_some() || picker_hover_left {
            response.request_redraw = true;
            declare = true;
        }
        if engine.has_view_handlers() {
            engine.set_focus_state(self.focused, self.focus_visible);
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
            let press = self.pressed.zip(pointer_down);
            let fraction = press.and_then(|(owner, (_, point))| {
                self.pointer_fraction_at(engine, owner, point.x, point.y)
            });
            engine.set_pointer_press(press.map(|(owner, (mods, _))| (owner, mods)), fraction);
        }
        if let Some((phase, point)) = drag_event
            && self.update_drag_contact(
                engine,
                phase,
                point,
                previous_owner,
                pointer_down.is_some(),
            )
        {
            declare = true;
            response.request_redraw = true;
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
        if self.route_view_input(engine, &event) {
            *declare = true;
            let mut response = EventResponse::handled();
            response.consume_key_text = matches!(event, UiEvent::Key(_));
            return response;
        }
        if self.route_gesture(engine, &event) {
            *declare = true;
            return EventResponse::handled();
        }
        let route = if let Some(down) = self.take_collection_tap(engine, &event) {
            TouchRoute::Resume(down)
        } else {
            self.touch_scroll_event(engine, &event, declare)
        };
        match route {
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
            && let Some((owner, binding)) = self
                .focused
                .and_then(|focused| engine.scoped_shortcut_owner(focused, key))
            && self.modal_allows(engine, owner)
            && engine.node(owner).is_some_and(|node| !node.style.disabled)
        {
            engine.activate_scoped_shortcut(owner, binding);
            return EventResponse {
                handled: true,
                request_redraw: true,
                consume_key_text: true,
                ..EventResponse::IGNORED
            };
        }
        if let UiEvent::Key(key) = &event
            && key.phase == KeyPhase::Down
            && !key.repeat
            && key.modifiers.is_empty()
            && key.key == "Escape"
            && let Some(scope) = self.focused_escape_scope(engine)
            && self.modal_allows(engine, scope)
        {
            engine.queue_click(scope);
            return EventResponse {
                consume_key_text: true,
                ..EventResponse::handled()
            };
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
            let rows = matches!(
                style.role,
                Some(plico::WidgetRole::Table | plico::WidgetRole::Tree)
            );
            let multi_rows = style.collection_multi && rows;
            let page_key = rows && matches!(key.key.as_str(), "PageDown" | "PageUp");
            let row_move = page_key && !cfg!(target_os = "macos")
                || matches!(key.key.as_str(), "ArrowUp" | "ArrowDown" | "Home" | "End");
            let row_shortcut = multi_rows
                && (row_move && key.modifiers == plico::Modifiers::SHIFT
                    || !cfg!(target_os = "macos")
                        && key.modifiers == plico::Modifiers::CONTROL
                        && (row_move || matches!(key.key.as_str(), " " | "Space")));
            if recursive
                || page_key && plain
                || row_shortcut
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
                // Persistent input snapshot for declaration-time queries;
                // pointer movement outside any control still redeclares.
                let previous_position = self.pointer_position;
                self.pointer_position = match p.phase {
                    PointerPhase::Leave | PointerPhase::Cancel => None,
                    _ => Some((p.position.x, p.position.y)),
                };
                let scrollbar_hit =
                    if p.phase == PointerPhase::Down && p.button == Some(PointerButton::Primary) {
                        self.scrollbar_at(engine, p.position)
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
                    self.pressed = None;
                    self.queue_owned_secondary_click(engine, owner);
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
                        text_input: Some(Self::input_enables_ime(engine, entity)),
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
                                    Self::input_enables_ime(engine, focused)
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
                            && engine
                                .node(e)
                                .is_some_and(|n| n.capabilities().contains(Capabilities::ACTIVATE))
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
                                (n.capabilities().contains(Capabilities::FOCUS)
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
                            && n.capabilities().contains(Capabilities::ACTIVATE)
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
