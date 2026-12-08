#[path = "../../../tests/support/key.rs"]
mod key_events;
use plico_renderer::{FrameSource, Modifiers, SemanticAction, SemanticRole, UiEvent};
use plico_tree::{Size, TreeTester, prelude::*};
#[derive(Default)]
struct Demo {
    input: String,
    value: f64,
    clicks: usize,
    checked: bool,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().show(ui, |ui| {
            text("Not a tab stop").show(ui);
            text_input("Editor", &mut self.input).show(ui);
            slider("Value", &mut self.value, 0.0..=10.0).show(ui);
            checkbox("Check", &mut self.checked).show(ui);
            if button("Action").show(ui).clicked() {
                self.clicks += 1;
            }
            button("Disabled").disabled(true).show(ui);
        });
    }
}
fn tab() -> UiEvent {
    key_events::press("Tab", Modifiers::empty())
}
#[test]
fn tab_navigation_and_assistive_activation_use_distinct_capabilities() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(400., 400.));
    let semantics = ui.semantics();
    let ids = [
        (SemanticRole::TextInput, "Editor"),
        (SemanticRole::Slider, "Value"),
        (SemanticRole::CheckBox, "Check"),
        (SemanticRole::Button, "Action"),
    ]
    .map(|(role, label)| semantics.node_by_role(role, label, None).unwrap().id);
    for id in ids.into_iter().chain([ids[0]]) {
        assert!(ui.source.dispatch(&mut ui.text, tab()).handled);
        ui.frame();
        assert_eq!(ui.semantics().focus, Some(id));
    }
    // A non-activatable editor/slider can be focused by an assistive click,
    // without emitting an application activation or changing its value.
    for id in [ids[0], ids[1]] {
        assert!(
            ui.source
                .handle_semantic_action(SemanticAction::Click { target: id })
        );
        ui.frame();
        assert_eq!(ui.semantics().focus, Some(id));
        assert_eq!(ui.view().clicks, 0);
        assert_eq!(ui.view().value, 0.);
    }
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Click { target: ids[2] })
    );
    ui.frame();
    assert!(ui.view().checked);
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Click { target: ids[3] })
    );
    ui.frame();
    assert_eq!(ui.view().clicks, 1);
}

#[test]
fn programmatic_dialog_focus_does_not_require_a_tab_stop() {
    struct EmptyDialog {
        open: bool,
    }

    impl TreeView for EmptyDialog {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let modal = modal("Empty", self.open).show(ui, |ui| {
                text("Read-only content").show(ui);
                button("Close dialog").show(ui).clicked()
            });
            if modal.dismissed() || modal.inner == Some(true) {
                self.open = false;
            }
        }
    }
    let mut ui = TreeTester::with_viewport(EmptyDialog { open: true }, Size::new(400., 400.));
    let snapshot = ui.semantics();
    let dialog = snapshot
        .node_by_role(SemanticRole::Dialog, "Empty", None)
        .unwrap()
        .id;
    let close = snapshot
        .node_by_role(SemanticRole::Button, "Close dialog", None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: dialog })
    );
    ui.frame();
    assert_eq!(ui.semantics().focus, Some(dialog));
    // The dialog itself accepts programmatic focus, but Tab enters its actual
    // control (the close button), not the dialog or read-only label.
    for _ in 0..2 {
        ui.source.dispatch(&mut ui.text, tab());
        ui.frame();
        assert_eq!(ui.semantics().focus, Some(close));
    }
}
