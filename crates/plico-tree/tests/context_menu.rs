use plico::{Modifiers, Shortcut};
use plico_renderer::{Point, PointerButton, PointerPhase, SemanticRole, UiEvent};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Action {
    Duplicate,
    Delete,
}

#[derive(Default)]
struct Demo {
    native: bool,
    unavailable: bool,
    chosen: Option<Action>,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let commands = [
            MenuItem::new(Action::Duplicate, "Duplicate")
                .disabled(self.unavailable)
                .shortcut(Shortcut::primary("d")),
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
                let (_, chosen) = context_menu("Commands")
                    .native(self.native)
                    .width(160.)
                    .focusable(false)
                    .show(ui, target, &commands, |ui| {
                        button("Child").show(ui);
                        text("Surface").show(ui);
                    });
                if chosen.is_some() {
                    self.chosen = chosen;
                }
                button("After").show(ui);
            });
    }
}

fn key(ui: &mut TreeTester<Demo>, name: &str, modifiers: Modifiers) -> bool {
    let handled = ui
        .source
        .dispatch(&mut ui.text, UiEvent::key_down(name, modifiers))
        .handled;
    ui.frame();
    handled
}

#[test]
fn pointer_and_keyboard_menu_use_different_attachments_and_restore_focus() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(500., 360.));
    let card = ui.node(SemanticRole::Group, "Card");
    let child = ui.node(SemanticRole::Button, "Child");
    let point = Point {
        x: f64::from(child.bounds[0] + 5.),
        y: f64::from(child.bounds[1] + 6.),
    };
    ui.dispatch_event(UiEvent::mouse(
        PointerPhase::Down,
        point,
        Some(PointerButton::Secondary),
        2,
        Modifiers::empty(),
    ));
    let menu = ui.node(SemanticRole::Menu, "Commands");
    assert!((f64::from(menu.bounds[0]) - point.x).abs() < 0.01);
    assert!((f64::from(menu.bounds[1]) - point.y).abs() < 0.01);
    ui.press_key("Escape");
    assert_eq!(ui.semantics().focus, Some(child.id));

    assert!(key(&mut ui, "F10", Modifiers::SHIFT));
    let menu = ui.node(SemanticRole::Menu, "Commands");
    assert!(menu.bounds[1] >= card.bounds[3]);
    ui.click("Duplicate");
    assert_eq!(ui.view().chosen, Some(Action::Duplicate));
    assert_eq!(ui.semantics().focus, Some(child.id));
}

#[test]
fn only_enabled_shortcuts_in_the_focused_target_are_dispatched() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(500., 360.));
    let primary = Modifiers::PRIMARY;
    ui.press_key("Tab");
    assert_eq!(
        ui.semantics().focus,
        Some(ui.node_id(SemanticRole::Button, "Before"))
    );
    assert!(!key(&mut ui, "ContextMenu", Modifiers::empty()));
    assert!(!key(&mut ui, "d", primary));
    assert_eq!(ui.view().chosen, None);
    ui.press_key("Tab");
    assert_eq!(
        ui.semantics().focus,
        Some(ui.node_id(SemanticRole::Button, "Child"))
    );
    assert!(!key(&mut ui, "x", primary));
    assert_eq!(ui.view().chosen, None);
    assert!(key(&mut ui, "d", primary));
    assert_eq!(ui.view().chosen, Some(Action::Duplicate));

    assert!(key(&mut ui, "ContextMenu", Modifiers::empty()));
    let child = ui.node_bounds(SemanticRole::Button, "Child");
    ui.click_point((child[0] + child[2]) * 0.5, (child[1] + child[3]) * 0.5);
    ui.semantics().expect_absent(SemanticRole::Menu, "Commands");

    assert!(key(&mut ui, "ContextMenu", Modifiers::empty()));
    ui.press_key("Tab");
    assert_eq!(
        ui.semantics().focus,
        Some(ui.node_id(SemanticRole::Button, "After"))
    );
    ui.semantics().expect_absent(SemanticRole::Menu, "Commands");
}

#[test]
fn host_menu_tracks_the_pointer_and_revalidates_actions_on_completion() {
    use plico_renderer::{
        FrameSource,
        platform::{EffectPayload, EffectResult},
    };
    let mut ui = TreeTester::new(Demo {
        native: true,
        ..Demo::default()
    });
    let child = ui.node(SemanticRole::Button, "Child");
    let point = Point {
        x: f64::from(child.bounds[0] + 5.),
        y: f64::from(child.bounds[1] + 6.),
    };
    for unavailable in [true, false] {
        ui.view_mut().unavailable = false;
        ui.frame();
        ui.dispatch_event(UiEvent::mouse(
            PointerPhase::Down,
            point,
            Some(PointerButton::Secondary),
            2,
            Modifiers::empty(),
        ));
        let request = ui.source.take_effect().unwrap();
        let EffectPayload::ContextMenuShow(menu) = &request.payload else {
            panic!("menu")
        };
        let p = menu.position.as_ref().unwrap();
        assert_eq!((p.x, p.y), (point.x.round() as i32, point.y.round() as i32));
        let first = menu.items[0].as_command().unwrap();
        assert!(first.details.unwrap().shortcut.is_some());
        assert!(!menu.items[1].as_command().unwrap().enabled);
        ui.view_mut().unavailable = unavailable;
        ui.frame();
        ui.source.complete_effect(
            request.reply(EffectResult::ContextMenuSelection(Some(first.id.into()))),
        );
        assert_eq!(
            ui.view().chosen,
            (!unavailable).then_some(Action::Duplicate)
        );
        assert!(ui.source.take_effect().is_none());
    }
}
