use plico::{Modifiers, Shortcut};
use plico_renderer::{
    KeyEvent, KeyPhase, Point, PointerButton, PointerEvent, PointerPhase, SemanticNode,
    SemanticRole, UiEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Action {
    Duplicate,
    Delete,
}

#[derive(Default)]
struct Demo {
    chosen: Option<Action>,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let commands = [
            MenuItem::new(Action::Duplicate, "Duplicate").shortcut(Shortcut::primary("d")),
            MenuItem::new(Action::Delete, "Delete")
                .shortcut(Shortcut::primary("x"))
                .disabled(true),
        ];
        column()
            .padding(20.)
            .gap(12.)
            .align(Align::Start)
            .show(ui, |ui| {
                button("Before").show(ui);
                let target = row().group("Card").gap(12.).padding(8.);
                let (_, chosen) = context_menu("Commands").width(160.).focusable(false).show(
                    ui,
                    target,
                    &commands,
                    |ui| {
                        button("Child").show(ui);
                        text("Surface").show(ui);
                    },
                );
                if chosen.is_some() {
                    self.chosen = chosen;
                }
                button("After").show(ui);
            });
    }
}

fn node(ui: &TreeTester<Demo>, role: SemanticRole, label: &str) -> SemanticNode {
    ui.semantics()
        .node_by_role(role, label, None)
        .unwrap()
        .clone()
}

fn key(ui: &mut TreeTester<Demo>, name: &str, modifiers: Modifiers) -> bool {
    let handled = ui
        .source
        .dispatch(
            &mut ui.text,
            UiEvent::Key(KeyEvent::logical(KeyPhase::Down, name, modifiers)),
        )
        .handled;
    ui.frame();
    handled
}

#[test]
fn pointer_and_keyboard_menu_use_different_attachments_and_restore_focus() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(500., 360.));
    let card = node(&ui, SemanticRole::Group, "Card");
    let child = node(&ui, SemanticRole::Button, "Child");
    let point = Point {
        x: f64::from(child.bounds[0] + 5.),
        y: f64::from(child.bounds[1] + 6.),
    };
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Down,
            position: point,
            button: Some(PointerButton::Secondary),
            buttons: 2,
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        }),
    );
    ui.frame();
    let menu = node(&ui, SemanticRole::Menu, "Commands");
    assert!((f64::from(menu.bounds[0]) - point.x).abs() < 0.01);
    assert!((f64::from(menu.bounds[1]) - point.y).abs() < 0.01);
    ui.press_key("Escape");
    assert_eq!(ui.semantics().focus, Some(child.id));

    assert!(key(&mut ui, "F10", Modifiers::SHIFT));
    let menu = node(&ui, SemanticRole::Menu, "Commands");
    assert!(menu.bounds[1] >= card.bounds[3]);
    ui.click("Duplicate");
    assert_eq!(ui.view().chosen, Some(Action::Duplicate));
    assert_eq!(ui.semantics().focus, Some(child.id));
}

#[test]
fn only_enabled_shortcuts_in_the_focused_target_are_dispatched() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(500., 360.));
    let primary = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    ui.press_key("Tab");
    assert_eq!(
        ui.semantics().focus,
        Some(node(&ui, SemanticRole::Button, "Before").id)
    );
    assert!(!key(&mut ui, "ContextMenu", Modifiers::empty()));
    assert!(!key(&mut ui, "d", primary));
    assert_eq!(ui.view().chosen, None);
    ui.press_key("Tab");
    assert_eq!(
        ui.semantics().focus,
        Some(node(&ui, SemanticRole::Button, "Child").id)
    );
    assert!(!key(&mut ui, "x", primary));
    assert_eq!(ui.view().chosen, None);
    assert!(key(&mut ui, "d", primary));
    assert_eq!(ui.view().chosen, Some(Action::Duplicate));

    assert!(key(&mut ui, "ContextMenu", Modifiers::empty()));
    let child = node(&ui, SemanticRole::Button, "Child").bounds;
    ui.click_point((child[0] + child[2]) * 0.5, (child[1] + child[3]) * 0.5);
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Menu, "Commands", None)
            .is_none()
    );

    assert!(key(&mut ui, "ContextMenu", Modifiers::empty()));
    ui.press_key("Tab");
    assert_eq!(
        ui.semantics().focus,
        Some(node(&ui, SemanticRole::Button, "After").id)
    );
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Menu, "Commands", None)
            .is_none()
    );
}
