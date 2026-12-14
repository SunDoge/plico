use std::time::Duration;

use plico_renderer::{FrameSource, SemanticAction, SemanticRole, TextContext, UiEvent};
use plico_tree::prelude::*;
#[derive(Default)]
struct Form {
    query: String,
    mount: bool,
    disabled: bool,
    request: bool,
    fallback: usize,
    dialog: bool,
}
impl TreeView for Form {
    fn on_unhandled_key(&mut self, _: &plico_renderer::KeyEvent, _: Duration) -> bool {
        self.fallback += 1;
        true
    }
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            if self.mount {
                text_input("Search", &mut self.query)
                    .autofocus(true)
                    .disabled(self.disabled)
                    .request_focus(std::mem::take(&mut self.request))
                    .navigation(true)
                    .show(ui);
            }
            button("Other").show(ui);
            let result = modal("Dialog", self.dialog).show(ui, |ui| {
                button("Inside").show(ui);
            });
            if result.dismissed() {
                self.dialog = false;
            }
        });
    }
}
#[test]
fn autofocus_is_mount_scoped_explicit_request_and_focus_restore_are_one_shot() {
    let mut s = TreeSource::new(Form {
        mount: true,
        ..Form::default()
    });
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    let input = s.focused().unwrap();
    let other = s
        .semantics()
        .node_by_role(SemanticRole::Button, "Other", None)
        .unwrap()
        .id;
    s.handle_semantic_action(SemanticAction::Focus { target: other });
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    assert_ne!(s.focused(), Some(input), "autofocus must not steal focus");
    s.update(|view| view.request = true);
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    assert_eq!(s.focused(), Some(input));
    s.handle_event(UiEvent::Focus(false));
    assert!(!s.has_focused_text_input());
    assert!(s.ime_state().is_none());
    s.handle_event(UiEvent::Focus(true));
    assert_eq!(s.focused(), Some(input));
    assert_eq!(s.ime_state().unwrap().client_id, input.raw());
    s.update(|view| view.mount = false);
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    assert!(s.focused().is_none());
    s.update(|view| view.mount = true);
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    assert!(s.focused().is_some());
    assert_ne!(s.focused(), Some(input), "remount gets a fresh entity");
    s.update(|view| {
        view.disabled = true;
        view.request = true;
    });
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    assert!(s.focused().is_none());
}

fn key(value: &str, modifiers: plico_renderer::Modifiers) -> UiEvent {
    let committed_text =
        (modifiers.is_empty() && value.chars().count() == 1).then(|| value.to_owned());
    UiEvent::Key(plico_renderer::KeyEvent {
        phase: plico_renderer::KeyPhase::Down,
        key: value.into(),
        key_without_modifiers: value.into(),
        code: value.into(),
        text: committed_text.clone(),
        text_with_all_modifiers: committed_text,
        location: plico_renderer::KeyLocation::Standard,
        modifiers,
        repeat: false,
        synthetic: false,
    })
}
#[test]
fn window_key_fallback_does_not_intercept_editing_composition_or_modal_input() {
    use plico_renderer::{ImeEvent, Modifiers};
    let mut s = TreeSource::new(Form {
        mount: true,
        ..Form::default()
    });
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    let input = s.focused().unwrap();
    s.handle_event(UiEvent::TextInput("query".into()));
    assert_eq!(s.view().query, "query");
    assert!(!s.handle_event(key("r", Modifiers::empty())).handled);
    assert_eq!(s.view().fallback, 0);
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    assert!(s.handle_event(key("a", primary)).handled);
    assert_eq!(s.view().fallback, 0);
    s.handle_event(UiEvent::Ime(ImeEvent::Preedit {
        text: "input".into(),
        cursor: None,
    }));
    assert!(!s.handle_event(key("F2", Modifiers::empty())).handled);
    assert_eq!(s.view().fallback, 0);
    s.handle_event(UiEvent::Ime(ImeEvent::Disabled));
    assert!(s.handle_event(key("F2", Modifiers::empty())).handled);
    assert_eq!(s.view().fallback, 1);
    s.update(|view| view.dialog = true);
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    s.handle_event(key("F2", Modifiers::empty()));
    assert_eq!(s.view().fallback, 1);
    let inside = s
        .semantics()
        .node_by_role(SemanticRole::Button, "Inside", None)
        .unwrap()
        .id;
    assert!(s.handle_semantic_action(SemanticAction::Focus { target: inside }));
    // Repeated requests for an input behind a modal must not break the focus trap.
    s.update(|view| view.request = true);
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    assert_eq!(s.focused().unwrap().raw(), inside);
    assert!(!s.handle_semantic_action(SemanticAction::Focus {
        target: input.raw()
    }));
    assert!(s.ime_state().is_none());
    s.handle_event(UiEvent::TextInput("blocked".into()));
    assert_eq!(s.view().query, "query");

    s.update(|view| view.dialog = false);
    s.prepare_layout(&mut tcx, 400, 300).unwrap();
    assert_eq!(s.focused(), Some(input));
}
