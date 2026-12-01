use crate::{Adapter, input::InputMenuTarget, selection::MenuTarget};
use plico::{ContextMenuInvocation, ContextMenuSelection, Entity, Key};
use plico_renderer::ClipboardRequest;
use plico_renderer::platform::{
    ContextMenuRequest, EffectCompletion, EffectId, EffectOp, EffectPayload, EffectRequest,
    EffectResult, EffectScope, MenuPosition, WindowResourceKey, initial_window_resource_key,
};
use std::collections::{HashMap, VecDeque};

pub(super) struct Effects {
    pub(super) window: WindowResourceKey,
    next: u32,
    pending: HashMap<EffectId, (EffectOp, Route)>,
    clipboard: VecDeque<(EffectPayload, Route)>,
}

enum Route {
    View(EffectId),
    SelectionMenu(MenuTarget),
    InputMenu(InputMenuTarget),
    InputPaste(InputMenuTarget),
    Internal,
    Menu {
        owner: Entity,
        tag: Option<Key>,
        item: Option<Key>,
        anchored: bool,
    },
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            window: initial_window_resource_key(0),
            next: 0,
            pending: HashMap::new(),
            clipboard: VecDeque::new(),
        }
    }
}

impl Effects {
    pub(super) fn has_window_menu(&self) -> bool {
        self.pending
            .values()
            .any(|(op, _)| *op == plico_renderer::platform::effect::builtin::CONTEXT_MENU_SHOW)
    }

    fn allocate(&mut self) -> EffectId {
        loop {
            self.next = self
                .next
                .checked_add(1)
                .expect("source effect IDs exhausted");
            let id = EffectId(self.next);
            if !self.pending.contains_key(&id) {
                return id;
            }
        }
    }

    pub(super) fn menu(
        &mut self,
        adapter: &mut Adapter,
        request: ContextMenuInvocation,
    ) -> EffectRequest {
        let route = Route::Menu {
            owner: request.owner,
            tag: request.tag,
            item: request.item,
            anchored: request.anchored,
        };
        self.register_menu(adapter, request, route)
    }

    pub(super) fn selection_menu(
        &mut self,
        adapter: &mut Adapter,
        request: ContextMenuInvocation,
        target: MenuTarget,
    ) -> EffectRequest {
        self.register_menu(adapter, request, Route::SelectionMenu(target))
    }

    pub(super) fn input_menu(
        &mut self,
        adapter: &mut Adapter,
        request: ContextMenuInvocation,
        target: InputMenuTarget,
    ) -> EffectRequest {
        self.register_menu(adapter, request, Route::InputMenu(target))
    }

    fn register_menu(
        &mut self,
        adapter: &mut Adapter,
        request: ContextMenuInvocation,
        route: Route,
    ) -> EffectRequest {
        let payload = EffectPayload::ContextMenuShow(ContextMenuRequest {
            window_id: self.window,
            position: request.position.map(|[x, y]| MenuPosition { x, y }),
            right_to_left: request.right_to_left,
            keyboard_focus: request.keyboard_focus,
            items: request.items,
        });
        let effect = self.window_effect(payload, route);
        adapter.native_menu_opened(effect.id, request.owner);
        effect
    }

    fn window_effect(&mut self, payload: EffectPayload, route: Route) -> EffectRequest {
        let id = self.allocate();
        self.pending.insert(id, (payload.op(), route));
        EffectRequest {
            id,
            scope: EffectScope::Window(self.window),
            payload,
        }
    }

    pub(super) fn haptic(&mut self, feedback: plico::HapticFeedback) -> EffectRequest {
        self.window_effect(EffectPayload::Haptic { feedback }, Route::Internal)
    }

    pub(super) fn open_url(&mut self, url: String) -> EffectRequest {
        self.window_effect(EffectPayload::OpenUrl { url }, Route::Internal)
    }

    pub(super) fn write_clipboard(&mut self, text: String) -> EffectRequest {
        self.window_effect(EffectPayload::ClipboardWrite { text }, Route::Internal)
    }

    pub(super) fn take_clipboard(&mut self) -> Option<EffectRequest> {
        let (payload, route) = self.clipboard.pop_front()?;
        Some(self.window_effect(payload, route))
    }

    pub(super) fn view(&mut self, mut request: EffectRequest) -> EffectRequest {
        let original = request.id;
        if self.pending.contains_key(&original) {
            request.id = self.allocate();
        }
        self.pending
            .insert(request.id, (request.payload.op(), Route::View(original)));
        request
    }

    pub(super) fn complete(
        &mut self,
        engine: &mut plico::Engine,
        adapter: &mut Adapter,
        mut completion: EffectCompletion,
        view: impl FnOnce(EffectCompletion) -> bool,
    ) -> bool {
        match self.pending.get(&completion.id) {
            Some((op, _)) if completion.op != *op => return false,
            None => return view(completion),
            _ => {}
        }
        if completion.op == plico_renderer::platform::effect::builtin::CONTEXT_MENU_SHOW {
            adapter.native_menu_closed(completion.id);
        }
        match self.pending.remove(&completion.id).map(|(_, route)| route) {
            Some(Route::Menu {
                owner,
                tag,
                item,
                anchored,
            }) => {
                let closed = anchored && engine.close_button_menu(owner);
                let selected = match completion.result {
                    EffectResult::ContextMenuSelection(Some(command))
                        if !anchored
                            || closed
                                && engine
                                    .node(owner)
                                    .is_some_and(|n| n.style.native_menu_trigger) =>
                    {
                        engine.complete_context_menu(
                            owner,
                            ContextMenuSelection { tag, item, command },
                        )
                    }
                    _ => false,
                };
                closed || selected
            }
            Some(Route::SelectionMenu(target)) => {
                if let EffectResult::ContextMenuSelection(Some(command)) = completion.result {
                    let (declare, clipboard) =
                        adapter.apply_selection_menu(engine, target, &command);
                    let payload = match clipboard {
                        Some(ClipboardRequest::Write(text)) => {
                            Some(EffectPayload::ClipboardWrite { text })
                        }
                        Some(ClipboardRequest::WriteContent(content)) => {
                            Some(EffectPayload::ClipboardWriteContent(*content))
                        }
                        _ => None,
                    };
                    self.clipboard
                        .extend(payload.map(|payload| (payload, Route::Internal)));
                    return declare;
                }
                // A menu selection changes retained selection paint, not declarations.
                false
            }
            Some(Route::InputMenu(target)) => {
                if let EffectResult::ContextMenuSelection(Some(command)) = completion.result
                    && target.current(adapter, engine)
                    && target.accepts(engine, &command)
                {
                    match Adapter::edit_input_selection(target.buffer(), &command) {
                        Some(ClipboardRequest::Write(text)) => self
                            .clipboard
                            .push_back((EffectPayload::ClipboardWrite { text }, Route::Internal)),
                        Some(ClipboardRequest::Read) => self
                            .clipboard
                            .push_back((EffectPayload::ClipboardRead, Route::InputPaste(target))),
                        _ => {}
                    }
                    return true;
                }
                false
            }
            Some(Route::InputPaste(target)) => {
                if let EffectResult::ClipboardText(text) = completion.result {
                    let text = zeroize::Zeroizing::new(text.unwrap_or_default());
                    if target.current(adapter, engine) && target.accepts(engine, "paste") {
                        target.paste(adapter, engine, text);
                        return true;
                    }
                }
                false
            }
            Some(Route::Internal) => false,
            Some(Route::View(original)) => {
                completion.id = original;
                view(completion)
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{HostView, testing::Tester};
    use plico::{
        HapticFeedback,
        prelude::*,
        widgets::mobile::{Look, mobile_switch, wheel},
    };
    use plico_renderer::platform::{EffectCompletion, EffectPayload, EffectResult, EffectScope};

    #[derive(Default)]
    struct Controls {
        enabled: bool,
        value: usize,
    }

    impl HostView for Controls {
        #[component]
        fn show(&mut self, cx: &mut UiContext) {
            mobile_switch(cx, "Alerts", &mut self.enabled, Look::Material);
            wheel(cx, "Size", &mut self.value, &["Small", "Medium", "Large"]);
        }
    }

    #[test]
    fn switch_and_wheel_route_haptics_once_for_each_interaction() {
        let mut ui = Tester::new(Controls::default(), 320, 420).unwrap();
        assert!(ui.take_effect().is_none());
        let feedback = |ui: &mut Tester<Controls>, expected| {
            let request = ui.take_effect().unwrap();
            assert!(matches!(request.scope, EffectScope::Window(_)));
            assert_eq!(
                request.payload,
                EffectPayload::Haptic { feedback: expected }
            );
            ui.complete_effect(EffectCompletion {
                id: request.id,
                op: request.payload.op(),
                result: EffectResult::Unit,
            })
            .unwrap();
            assert!(ui.take_effect().is_none());
        };
        ui.click("Alerts").unwrap();
        feedback(&mut ui, HapticFeedback::Light);
        ui.update_view(|view| view.value = 1).unwrap();
        assert!(ui.take_effect().is_none());
        ui.press_at(90., 120.).unwrap();
        ui.move_pointer(90., 98.).unwrap();
        feedback(&mut ui, HapticFeedback::Selection);
        ui.move_pointer(90., 96.).unwrap();
        assert!(ui.take_effect().is_none());
        ui.release_at(90., 96.).unwrap();
    }
}
