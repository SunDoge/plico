use plico::prelude::*;
use plico_renderer::{SemanticRole, SemanticToggleState, UiEvent};
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct Format {
    bold: bool,
    italics: bool,
    preview: bool,
    disabled: bool,
    changes: usize,
    actions: usize,
    guides: bool,
}

impl HostView for Format {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).gap(10.).padding(10.).children(|cx| {
            button(cx).text("Before");
            toggle_group(cx, "Style").fill_equally().children(|cx| {
                self.changes += usize::from(toggle_button(cx, "Bold", &mut self.bold).changed());
                self.changes += usize::from(
                    toggle_button(cx, "Italic style", &mut self.italics)
                        .disabled(self.disabled)
                        .changed(),
                );
                self.actions += usize::from(button(cx).text("Reset").clicked());
            });
            button(cx).text("After");
            toolbar(cx).aria_label("Preview tools").children(|cx| {
                button(cx).text("Fit");
                toggle_group(cx, "Overlay").children(|cx| {
                    toggle_button(cx, "Guides", &mut self.guides).response();
                });
                toggle_button(cx, "Preview", &mut self.preview).response();
            });
            button(cx).text("Close");
        });
    }
}

#[test]
fn toolbar_owns_the_tab_stop_for_its_nested_toggle_group() {
    let mut ui = tester();
    for _ in 0..4 {
        ui.key("Tab").unwrap();
    }
    focus(&ui, "Fit");
    ui.key("ArrowRight").unwrap();
    focus(&ui, "Guides");
    ui.key("ArrowRight").unwrap();
    focus(&ui, "Preview");
    ui.key("ArrowRight").unwrap();
    focus(&ui, "Fit");
    ui.key("ArrowRight").unwrap();
    focus(&ui, "Guides");
    ui.key("Tab").unwrap();
    focus(&ui, "Close");
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Tab",
        Modifiers::SHIFT,
    )))
    .unwrap();
    focus(&ui, "Guides");
    assert!(!ui.view().guides && !ui.view().preview);
    let toolbar = ui
        .get_by_role(SemanticRole::Toolbar, "Preview tools")
        .unwrap();
    let group = ui.get_by_role(SemanticRole::Group, "Overlay").unwrap();
    assert!(toolbar.children.contains(&group.id));
}

fn tester() -> Tester<Format> {
    Tester::new(Format::default(), 360, 260).unwrap()
}

fn focus(ui: &Tester<Format>, label: &str) {
    let target = ui.get_by_role(SemanticRole::Button, label).unwrap();
    assert_eq!(ui.snapshot().focus, Some(target.id));
}

#[test]
fn group_uses_one_tab_stop_remembers_focus_and_keeps_values_independent() {
    let mut ui = tester();
    ui.key("Tab").unwrap();
    focus(&ui, "Before");
    ui.key("Tab").unwrap();
    focus(&ui, "Bold");
    ui.key("ArrowUp").unwrap();
    focus(&ui, "Reset");
    ui.key("ArrowRight").unwrap();
    focus(&ui, "Bold");
    ui.key("Space").unwrap();
    ui.key("ArrowDown").unwrap();
    focus(&ui, "Italic style");
    ui.key("Space").unwrap();
    assert!(ui.view().bold && ui.view().italics);
    assert_eq!(ui.view().changes, 2);
    ui.key("Tab").unwrap();
    focus(&ui, "After");
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "Tab",
        Modifiers::SHIFT,
    )))
    .unwrap();
    focus(&ui, "Italic style");
    ui.update_view(|state| state.disabled = true).unwrap();
    ui.click("Bold").unwrap();
    ui.key("ArrowRight").unwrap();
    focus(&ui, "Reset");
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().actions, 1);
    assert!(!ui.view().bold && ui.view().italics);
}

#[test]
fn space_activates_on_release_and_accessibility_reports_persistent_press() {
    let mut ui = tester();
    ui.key("Tab").unwrap();
    ui.key("Tab").unwrap();
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        " ",
        Modifiers::empty(),
    )))
    .unwrap();
    assert!(!ui.view().bold);
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Up,
        " ",
        Modifiers::empty(),
    )))
    .unwrap();
    assert!(ui.view().bold);

    let group = ui.get_by_role(SemanticRole::Group, "Style").unwrap();
    let bold = ui.get_by_role(SemanticRole::Button, "Bold").unwrap();
    let italics = ui
        .get_by_role(SemanticRole::Button, "Italic style")
        .unwrap();
    let action = ui.get_by_role(SemanticRole::Button, "Reset").unwrap();
    assert_eq!(group.children, [bold.id, italics.id, action.id]);
    assert_eq!(bold.states.pressed, Some(SemanticToggleState::On));
    assert_eq!(italics.states.pressed, Some(SemanticToggleState::Off));
    assert_eq!(action.states.pressed, None);
    let width = |node: &plico_renderer::SemanticNode| node.bounds[2] - node.bounds[0];
    assert!((width(&bold) - width(&italics)).abs() < 1.);
    assert!((width(&bold) - width(&action)).abs() < 1.);

    ui.click("Preview").unwrap();
    assert!(ui.view().preview);
    assert_eq!(
        ui.get_by_role(SemanticRole::Button, "Preview")
            .unwrap()
            .states
            .pressed,
        Some(SemanticToggleState::On)
    );
}
