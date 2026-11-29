use std::{cell::RefCell, rc::Rc};

use plico::prelude::*;
use plico_renderer::{
    ClipboardRequest, EffectCompletion, ImeEvent, KeyEvent, KeyPhase, UiEvent,
    platform::{EffectPayload, EffectResult},
};
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Editors {
    value: TextBuffer,
    draft: String,
    pastes: Rc<RefCell<Vec<String>>>,
    intercept: bool,
}

impl HostView for Editors {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).gap(12.).padding(8.).children(|cx| {
            let limited = text_input(cx, "Limited", &self.value).max_length(4);
            if self.intercept {
                let pastes = self.pastes.clone();
                limited
                    .on_paste(move |text| {
                        pastes.borrow_mut().push(text.to_owned());
                        text.starts_with("block")
                    })
                    .response();
            } else {
                limited.response();
            }
            text_input(cx, "Unlimited", &self.value);
            text_area_base(cx, "Draft", &mut self.draft).max_length(4);
        });
    }
}

fn tester(intercept: bool) -> Tester<Editors> {
    Tester::new(
        Editors {
            intercept,
            ..Editors::default()
        },
        500,
        300,
    )
    .unwrap()
}

fn shortcut(ui: &mut Tester<Editors>, key: &str, modifiers: Modifiers) -> Option<ClipboardRequest> {
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        key,
        primary | modifiers,
    )))
    .unwrap()
    .clipboard
}

fn value(ui: &Tester<Editors>) -> String {
    ui.view().value.text().unwrap()
}

#[test]
fn user_insertions_count_utf16_at_the_active_control_and_preserve_programmatic_text() {
    let mut ui = tester(false);
    ui.click("Limited").unwrap();
    ui.type_text("abc").unwrap();
    ui.type_text("🌱z").unwrap();
    assert_eq!(value(&ui), "abc");

    shortcut(&mut ui, "a", Modifiers::empty());
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "ab🌱z".into(),
        cursor: None,
    }))
    .unwrap();
    assert_eq!(value(&ui), "abc");
    ui.dispatch_event(UiEvent::Ime(ImeEvent::Commit("ab🌱z".into())))
        .unwrap();
    assert_eq!(value(&ui), "ab🌱");

    ui.click("Draft").unwrap();
    ui.type_text("a").unwrap();
    ui.key("Enter").unwrap();
    ui.type_text("🌱z").unwrap();
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().draft, "a\n🌱");

    ui.click("Unlimited").unwrap();
    shortcut(&mut ui, "a", Modifiers::empty());
    ui.type_text("unlimited").unwrap();
    assert_eq!(value(&ui), "unlimited");
    ui.click("Limited").unwrap();
    shortcut(&mut ui, "a", Modifiers::empty());
    ui.type_text("12345").unwrap();
    assert_eq!(value(&ui), "1234");
    shortcut(&mut ui, "z", Modifiers::empty());
    assert_eq!(value(&ui), "unlimited");
    shortcut(&mut ui, "z", Modifiers::SHIFT);
    assert_eq!(value(&ui), "1234");
    ui.update_view(|view| view.value.set("set by the application".to_owned().into()))
        .unwrap();
    assert_eq!(value(&ui), "set by the application");
}

#[test]
fn clipboard_shortcut_calls_the_mounted_handler_before_truncation() {
    let mut ui = tester(true);
    ui.click("Limited").unwrap();
    ui.type_text("old").unwrap();
    shortcut(&mut ui, "a", Modifiers::empty());
    let selection = ui.view().value.selection_display_bytes();
    assert_eq!(
        shortcut(&mut ui, "v", Modifiers::empty()),
        Some(ClipboardRequest::ReadIncludingEmpty)
    );
    for paste in ["block this", ""] {
        ui.dispatch_event(UiEvent::Paste(paste.into())).unwrap();
        assert_eq!(value(&ui), "old");
        assert_eq!(ui.view().value.selection_display_bytes(), selection);
    }
    ui.dispatch_event(UiEvent::Paste("a🌱z!".into())).unwrap();
    assert_eq!(value(&ui), "a🌱z");
    assert_eq!(*ui.view().pastes.borrow(), ["block this", "", "a🌱z!"]);
    shortcut(&mut ui, "z", Modifiers::empty());
    assert_eq!(value(&ui), "old");
    shortcut(&mut ui, "z", Modifiers::empty());
    assert_eq!(value(&ui), "");

    ui.update_view(|view| view.intercept = false).unwrap();
    assert_eq!(
        shortcut(&mut ui, "v", Modifiers::empty()),
        Some(ClipboardRequest::Read)
    );
    ui.dispatch_event(UiEvent::Paste("block this".into()))
        .unwrap();
    assert_eq!(value(&ui), "bloc");
    assert_eq!(ui.view().pastes.borrow().len(), 3);
}

fn paste_from_context_menu(ui: &mut Tester<Editors>, text: Option<&str>) {
    ui.key("ContextMenu").unwrap();
    let menu = ui.take_effect().unwrap();
    assert!(matches!(menu.payload, EffectPayload::ContextMenuShow(_)));
    ui.complete_effect(EffectCompletion {
        id: menu.id,
        op: menu.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("paste".into())),
    })
    .unwrap();
    let clipboard = ui.take_effect().unwrap();
    assert_eq!(clipboard.payload, EffectPayload::ClipboardRead);
    ui.complete_effect(EffectCompletion {
        id: clipboard.id,
        op: clipboard.payload.op(),
        result: EffectResult::ClipboardText(text.map(str::to_owned)),
    })
    .unwrap();
}

#[test]
fn context_menu_paste_uses_the_same_length_and_interception_policy() {
    let mut ui = tester(true);
    ui.click("Limited").unwrap();
    ui.type_text("old").unwrap();
    shortcut(&mut ui, "a", Modifiers::empty());
    paste_from_context_menu(&mut ui, None);
    paste_from_context_menu(&mut ui, Some("block this"));
    assert_eq!(value(&ui), "old");
    paste_from_context_menu(&mut ui, Some("ab🌱z"));
    assert_eq!(value(&ui), "ab🌱");
    assert_eq!(*ui.view().pastes.borrow(), ["", "block this", "ab🌱z"]);
}
