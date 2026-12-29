use plico_tree::testing::prelude::*;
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
            button("Action").on_click(|| self.clicks += 1).show(ui);
            button("Disabled").disabled(true).show(ui);
        });
    }
}
fn tab() -> UiEvent {
    plico_renderer::testing::key_press("Tab", Modifiers::empty())
}
#[test]
fn tab_navigation_and_assistive_activation_use_distinct_capabilities() {
    let mut ui = TreeTester::with_viewport(Demo::default(), (400., 400.));
    let semantics = ui.semantics();
    let ids = [
        (SemanticRole::TextInput, "Editor"),
        (SemanticRole::Slider, "Value"),
        (SemanticRole::CheckBox, "Check"),
        (SemanticRole::Button, "Action"),
    ]
    .map(|(role, label)| semantics.expect_node(role, label).id);
    for id in ids.into_iter().chain([ids[0]]) {
        ui.dispatch_without_frame(tab()).assert_handled();
        ui.frame();
        ui.assert_focused(id);
    }
    // A non-activatable editor/slider can be focused by an assistive click,
    // without emitting an application activation or changing its value.
    for id in [ids[0], ids[1]] {
        ui.perform_action(SemanticAction::Click { target: id });
        ui.assert_focused(id);
        assert_eq!(ui.view().clicks, 0);
        assert_eq!(ui.view().value, 0.);
    }
    ui.perform_action(SemanticAction::Click { target: ids[2] });
    assert!(ui.view().checked);
    ui.perform_action(SemanticAction::Click { target: ids[3] });
    assert_eq!(ui.view().clicks, 1);
}

#[test]
fn programmatic_dialog_focus_does_not_require_a_tab_stop() {
    let mut ui = TreeTester::render_with((400., 400.), true, |open: &mut bool, ui| {
        let modal = modal("Empty", *open).show(ui, |ui| {
            text("Read-only content").show(ui);
            button("Close dialog").show(ui).clicked()
        });
        if modal.dismissed() || modal.inner == Some(true) {
            *open = false;
        }
    });
    let snapshot = ui.semantics();
    let dialog = snapshot.expect_node(SemanticRole::Dialog, "Empty").id;
    let close = snapshot
        .expect_node(SemanticRole::Button, "Close dialog")
        .id;
    ui.focus(dialog);
    ui.assert_focused(dialog);
    // The dialog itself accepts programmatic focus, but Tab enters its actual
    // control (the close button), not the dialog or read-only label.
    for _ in 0..2 {
        ui.dispatch_event(tab());
        ui.assert_focused(close);
    }
}
