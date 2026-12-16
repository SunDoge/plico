//! Window-owned effects for retained UI, including text editing menus.

use std::collections::{HashMap, VecDeque};

use plico_renderer::{
    ClipboardRequest, EventResponse, KeyPhase, PointerButton, PointerId, PointerPhase, UiEvent,
    platform::{
        ContextMenuRequest, EffectCompletion, EffectId, EffectOp, EffectPayload, EffectRequest,
        EffectResult, EffectScope, MenuPosition, WindowResourceKey, initial_window_resource_key,
    },
};

use crate::{NodeId, Widget, selection::SelectionMenu, widgets::TextInputWidget};

use super::{TreeSource, TreeView};

#[derive(Clone, Copy)]
struct Target {
    node: NodeId,
    revision: u64,
    focus_revision: u64,
    epoch: u64,
}

enum Route {
    View(EffectId),
    Dialog(std::sync::mpsc::Sender<EffectResult>),
    Hosted {
        node: NodeId,
        instance: u64,
        original: EffectId,
    },
    Menu(Target, Vec<String>),
    NativeMenu {
        anchor: NodeId,
        position_anchor: NodeId,
        window: WindowResourceKey,
        enabled: Vec<String>,
    },
    SelectionMenu(SelectionMenu, u64),
    Paste(Target),
    Internal,
}

pub(super) struct Effects {
    pub window: WindowResourceKey,
    next: u32,
    epoch: u64,
    pending: HashMap<EffectId, (EffectOp, Route)>,
    queued: VecDeque<EffectRequest>,
    selection_press: Option<(PointerId, SelectionMenu)>,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            window: initial_window_resource_key(0),
            next: 0,
            epoch: 0,
            pending: HashMap::new(),
            queued: VecDeque::new(),
            selection_press: None,
        }
    }
}

impl Effects {
    pub(super) fn set_window(&mut self, window: WindowResourceKey) {
        if self.window != window {
            self.window = window;
            self.epoch = self.epoch.wrapping_add(1);
            self.selection_press = None;
        }
    }

    fn enqueue_menu(
        &mut self,
        position: kurbo::Point,
        keyboard: bool,
        items: Vec<plico::ContextMenuItem>,
        route: Route,
    ) {
        self.enqueue(
            EffectPayload::ContextMenuShow(ContextMenuRequest {
                window_id: self.window,
                position: Some(MenuPosition {
                    x: position.x.round() as i32,
                    y: position.y.round() as i32,
                }),
                right_to_left: false,
                keyboard_focus: keyboard.then_some(plico::MenuKeyboardFocus::First),
                items,
            }),
            route,
        );
    }

    fn register(&mut self, op: EffectOp, route: Route) -> EffectId {
        loop {
            self.next = self.next.wrapping_add(1);
            let id = EffectId(self.next);
            if let std::collections::hash_map::Entry::Vacant(entry) = self.pending.entry(id) {
                entry.insert((op, route));
                return id;
            }
        }
    }

    fn enqueue(&mut self, payload: EffectPayload, route: Route) {
        let id = self.register(payload.op(), route);
        self.queued.push_back(EffectRequest {
            id,
            scope: EffectScope::Window(self.window),
            payload,
        });
    }
}

impl<V: TreeView> TreeSource<V> {
    pub(super) fn update_effect_window(&mut self, window: WindowResourceKey) -> bool {
        if self.effects.window == window {
            return false;
        }
        self.effects.set_window(window);
        self.effects
            .pending
            .retain(|_, (_, route)| !matches!(route, Route::NativeMenu { .. }));
        self.effects
            .queued
            .retain(|effect| self.effects.pending.contains_key(&effect.id));
        let menus = &mut self.tree.inner.native_menus;
        let changed = !menus.open.is_empty();
        for anchor in menus.open.drain() {
            self.tree.inner.tooltips.popup_closed(anchor);
        }
        menus.requests.clear();
        menus.selections.clear();
        if changed {
            self.tree.inner.refresh_tooltips();
            self.last_semantics = None;
        }
        changed
    }

    pub(super) fn drain_effect(&mut self) -> Option<EffectRequest> {
        while let Some(request) = self.tree.inner.native_menus.requests.pop_front() {
            let Some(rect) = self
                .tree
                .rect_of(request.position_anchor)
                .filter(|_| !self.tree.inner.is_inert(request.position_anchor))
            else {
                self.tree.inner.native_menus.remove(request.anchor);
                self.tree.inner.tooltips.popup_closed(request.anchor);
                continue;
            };
            let mut enabled = Vec::new();
            collect_enabled(&request.items, &mut enabled);
            self.effects.enqueue(
                EffectPayload::ContextMenuShow(ContextMenuRequest {
                    window_id: self.effects.window,
                    position: Some(MenuPosition {
                        x: if request.rtl { rect.x1 } else { rect.x0 }.round() as i32,
                        y: rect.y1.round() as i32,
                    }),
                    right_to_left: request.rtl,
                    keyboard_focus: request.keyboard,
                    items: request.items,
                }),
                Route::NativeMenu {
                    anchor: request.anchor,
                    position_anchor: request.position_anchor,
                    window: self.effects.window,
                    enabled,
                },
            );
        }
        while let Some((payload, reply)) = self.tree.inner.pending_dialogs.pop_front() {
            self.effects.enqueue(payload, Route::Dialog(reply));
        }
        while let Some(url) = self.tree.inner.pending_urls.pop_front() {
            self.effects
                .enqueue(EffectPayload::OpenUrl { url }, Route::Internal);
        }
        if let Some(effect) = self.effects.queued.pop_front() {
            return Some(effect);
        }
        for index in 0..self.tree.inner.hosted.nodes.len() {
            let node = self.tree.inner.hosted.nodes[index];
            let Some((instance, mut effect)) = self
                .tree
                .inner
                .pod_mut(node)
                .widget
                .as_deref_mut()
                .and_then(Widget::take_hosted_effect)
            else {
                continue;
            };
            if let EffectPayload::ContextMenuShow(menu) = &mut effect.payload {
                menu.window_id = self.effects.window;
                effect.scope = EffectScope::Window(self.effects.window);
            }
            effect.id = self.effects.register(
                effect.payload.op(),
                Route::Hosted {
                    node,
                    instance,
                    original: effect.id,
                },
            );
            return Some(effect);
        }
        let mut effect = self.view.take_effect()?;
        effect.id = self
            .effects
            .register(effect.payload.op(), Route::View(effect.id));
        Some(effect)
    }

    pub(super) fn finish_effect(&mut self, mut completion: EffectCompletion) {
        if !self
            .effects
            .pending
            .get(&completion.id)
            .is_some_and(|(op, _)| *op == completion.op)
        {
            return;
        }
        let (_, route) = self.effects.pending.remove(&completion.id).unwrap();
        match (route, completion.result) {
            (Route::Dialog(reply), result) => {
                if reply.send(result).is_ok() {
                    self.request_rebuild();
                }
            }
            (Route::View(original), result) => {
                completion.id = original;
                completion.result = result;
                self.view.complete_effect(completion);
            }
            (
                Route::Hosted {
                    node,
                    instance,
                    original,
                },
                result,
            ) => {
                let tree = &mut self.tree.inner;
                if tree.get_pod(node).is_some()
                    && let Some(widget) = tree.pod_mut(node).widget.as_deref_mut()
                {
                    completion.id = original;
                    completion.result = result;
                    widget.complete_hosted_effect(instance, completion);
                    self.poll_hosted_node(node);
                }
            }
            (
                Route::NativeMenu {
                    anchor,
                    position_anchor,
                    window,
                    enabled,
                },
                result,
            ) => {
                if window == self.effects.window
                    && self.tree.inner.native_menus.open.remove(&anchor)
                {
                    self.tree.inner.tooltips.popup_closed(anchor);
                    if let EffectResult::ContextMenuSelection(Some(command)) = result
                        && enabled.contains(&command)
                        && !self.tree.inner.is_inert(position_anchor)
                        && self
                            .tree
                            .inner
                            .get_pod(anchor)
                            .and_then(|pod| pod.widget.as_deref())
                            .is_some_and(Widget::interactive)
                    {
                        self.tree
                            .inner
                            .native_menus
                            .selections
                            .insert(anchor, command);
                        let _ = self.settle_after_input();
                    }
                    self.tree.inner.refresh_tooltips();
                    self.tree.needs_paint = true;
                    self.last_semantics = None;
                }
            }
            (Route::Menu(target, available), EffectResult::ContextMenuSelection(Some(command)))
                if available.contains(&command) && self.menu_target_current(target) =>
            {
                let mut clipboard = None;
                self.edit_accessible_widget(target.node.raw(), |widget| {
                    let input = widget
                        .as_any_mut()
                        .downcast_mut::<TextInputWidget>()
                        .unwrap();
                    let mut result = input.apply_menu_command(&command);
                    clipboard = result.clipboard.take();
                    result
                });
                match clipboard {
                    Some(ClipboardRequest::Write(text)) => self
                        .effects
                        .enqueue(EffectPayload::ClipboardWrite { text }, Route::Internal),
                    Some(ClipboardRequest::Read) => {
                        self.effects
                            .enqueue(EffectPayload::ClipboardRead, Route::Paste(target));
                    }
                    _ => {}
                }
            }
            (
                Route::SelectionMenu(menu, epoch),
                EffectResult::ContextMenuSelection(Some(command)),
            ) if epoch == self.effects.epoch => match command.as_str() {
                "copy" | "copy-source" => {
                    let mode = if command == "copy" {
                        plico::SelectionCopyMode::Display
                    } else {
                        plico::SelectionCopyMode::Source
                    };
                    let request = self.tree.inner.selection_menu_copy(menu, mode);
                    let payload = match request {
                        Some(ClipboardRequest::Write(text)) => {
                            Some(EffectPayload::ClipboardWrite { text })
                        }
                        Some(ClipboardRequest::WriteContent(content)) => {
                            Some(EffectPayload::ClipboardWriteContent(*content))
                        }
                        _ => None,
                    };
                    if let Some(payload) = payload {
                        self.effects.enqueue(payload, Route::Internal);
                    }
                }
                "selectAll" | "select-all" => {
                    self.tree.needs_paint |= self.tree.inner.selection_menu_select_all(menu);
                }
                _ => {
                    if self.tree.needs_rebuild && self.settle().is_err() {
                        return;
                    }
                    if self.tree.inner.selection_menu_command(menu, &command) {
                        let _ = self.settle();
                    }
                }
            },
            (Route::Paste(target), EffectResult::ClipboardText(Some(text)))
                if !text.is_empty() && self.menu_target_current(target) =>
            {
                self.edit_accessible_widget(target.node.raw(), |widget| {
                    let input = widget
                        .as_any_mut()
                        .downcast_mut::<TextInputWidget>()
                        .unwrap();
                    input.paste_from_menu(text)
                });
            }
            _ => {}
        }
    }

    fn menu_target_current(&self, target: Target) -> bool {
        let tree = &self.tree.inner;
        let Some(input) = self
            .tree
            .mounted_widget(target.node)
            .and_then(|widget| widget.as_any().downcast_ref::<TextInputWidget>())
        else {
            return false;
        };
        let modal = tree
            .overlays
            .iter()
            .rev()
            .copied()
            .find(|&node| self.tree.mounted_widget(node).is_some_and(Widget::is_modal));
        let allowed = modal.is_none_or(|modal| {
            let mut current = Some(target.node);
            while let Some(node) = current {
                if node == modal {
                    return true;
                }
                current = tree.get_pod(node).and_then(|pod| pod.parent);
            }
            false
        });
        allowed
            && target.epoch == self.effects.epoch
            && tree.focused == Some(target.node)
            && tree.focus_revision == target.focus_revision
            && input.menu_revision() == Some(target.revision)
    }

    pub(super) fn open_text_menu(
        &mut self,
        event: &UiEvent,
        has_explicit_menu: bool,
    ) -> Option<EventResponse> {
        let pointer = match event {
            UiEvent::Pointer(pointer) if pointer.phase == PointerPhase::Up => {
                let (id, mut menu) = self.effects.selection_press.take()?;
                if id != pointer.properties.id || pointer.button != Some(PointerButton::Secondary) {
                    self.effects.selection_press = Some((id, menu));
                    return None;
                }
                let at = kurbo::Point::new(pointer.position.x, pointer.position.y);
                if !self.tree.inner.selection_menu_current(&menu)
                    || !self.tree.inner.selection_menu_release_matches(&menu, at)
                {
                    return None;
                }
                menu.position.x = pointer.position.x;
                menu.position.y = pointer.position.y;
                self.enqueue_selection_menu(menu);
                return Some(selection_menu_response());
            }
            UiEvent::Pointer(pointer)
                if pointer.phase == PointerPhase::Down
                    && (pointer.button == Some(PointerButton::Secondary)
                        || (cfg!(target_os = "macos")
                            && pointer.button == Some(PointerButton::Primary)
                            && pointer.modifiers == plico::Modifiers::CONTROL)) =>
            {
                Some((
                    kurbo::Point::new(pointer.position.x, pointer.position.y),
                    pointer.properties.id,
                ))
            }
            UiEvent::Key(key)
                if key.phase == KeyPhase::Down
                    && !key.repeat
                    && ((key.key == "ContextMenu" && key.modifiers.is_empty())
                        || (key.key == "F10" && key.modifiers == plico::Modifiers::SHIFT)) =>
            {
                None
            }
            UiEvent::Pointer(pointer)
                if matches!(pointer.phase, PointerPhase::Down | PointerPhase::Cancel) =>
            {
                self.effects.selection_press = None;
                return None;
            }
            UiEvent::Focus(false) => {
                self.effects.selection_press = None;
                return None;
            }
            _ => return None,
        };
        self.effects.selection_press = None;
        let position = pointer.map(|(position, _)| position);
        let input = match position {
            Some(point) => self.tree.inner.pointer_target(point),
            None => self.tree.focused(),
        };
        if !has_explicit_menu
            && let Some(id) = input
            && let Some(response) = self.open_input_menu(id, position)
        {
            return Some(response);
        }
        let menu = self
            .tree
            .inner
            .prepare_selection_menu(position, has_explicit_menu)?;
        self.tree.needs_paint = true;
        self.last_semantics = None;
        if let Some((_, id)) = pointer.filter(|_| cfg!(target_os = "windows")) {
            self.effects.epoch = self.effects.epoch.wrapping_add(1);
            self.effects.selection_press = Some((id, menu));
        } else {
            self.enqueue_selection_menu(menu);
        }
        Some(selection_menu_response())
    }

    fn enqueue_selection_menu(&mut self, mut menu: SelectionMenu) {
        self.effects.epoch = self.effects.epoch.wrapping_add(1);
        self.effects.enqueue_menu(
            menu.position,
            menu.keyboard,
            menu.items(),
            Route::SelectionMenu(menu, self.effects.epoch),
        );
    }

    fn open_input_menu(
        &mut self,
        id: NodeId,
        pointer: Option<kurbo::Point>,
    ) -> Option<EventResponse> {
        let rect = self.tree.rect_of(id)?;
        let widget = self.tree.inner.get_pod(id)?.widget.as_deref()?;
        if !widget.interactive() || !widget.as_any().is::<TextInputWidget>() {
            return None;
        }
        let old_focus = self.tree.focused();
        if pointer.is_some() {
            self.tree.inner.set_focus(Some(id));
        }
        if old_focus != self.tree.focused() {
            self.settle().ok()?;
        }
        self.tree.inner.get_pod(id)?;
        let widget = self.tree.inner.pod_mut(id).widget.as_deref_mut()?;
        let input = widget.as_any_mut().downcast_mut::<TextInputWidget>()?;
        if let Some(point) = pointer {
            input.prepare_pointer_menu(point - rect.origin());
        }
        let revision = input.menu_revision()?;
        let position = pointer.unwrap_or_else(|| {
            let [x, y] = input.menu_anchor();
            rect.origin() + kurbo::Vec2::new(f64::from(x), f64::from(y))
        });
        let items = input.menu_items();
        let available = items
            .iter()
            .filter_map(|item| {
                let command = item.as_command()?;
                command.enabled.then(|| command.id.to_owned())
            })
            .collect();
        self.effects.epoch = self.effects.epoch.wrapping_add(1);
        let target = Target {
            node: id,
            revision,
            focus_revision: self.tree.inner.focus_revision,
            epoch: self.effects.epoch,
        };
        // A modal may have mounted during the focus declaration.
        if !self.menu_target_current(target) {
            return None;
        }
        self.effects.enqueue_menu(
            position,
            pointer.is_none(),
            items,
            Route::Menu(target, available),
        );
        self.tree.inner.mark_dirty(id, crate::DirtyFlags::PAINT);
        self.tree.needs_paint = true;
        self.last_semantics = None;
        Some(EventResponse {
            handled: true,
            consume_key_text: true,
            request_redraw: true,
            text_input: Some(true),
            ..EventResponse::IGNORED
        })
    }
}

fn collect_enabled(items: &[plico::ContextMenuItem], enabled: &mut Vec<String>) {
    for item in items {
        if let plico::ContextMenuItem::Submenu { items, .. } = item {
            collect_enabled(items, enabled);
        } else if let Some(command) = item.as_command()
            && command.enabled
        {
            enabled.push(command.id.to_owned());
        }
    }
}

fn selection_menu_response() -> EventResponse {
    EventResponse {
        handled: true,
        consume_key_text: true,
        request_redraw: true,
        text_input: Some(false),
        ..EventResponse::IGNORED
    }
}
