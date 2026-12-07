use std::time::Duration;

use plico_renderer::{
    FrameSource, PaintCommand, SemanticAction, SemanticRole, UiEvent, WindowMetrics,
};
use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct Menus {
    open: bool,
    declarations: usize,
}

impl TreeView for Menus {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        column().align(Align::Start).padding(20.).show(ui, |ui| {
            menu("Actions", &mut self.open).show(
                ui,
                &[
                    MenuItem::new("Duplicate", "Duplicate"),
                    MenuItem::new("Archive", "Archive"),
                ],
            );
            button("Outside").show(ui);
        });
    }
}

fn alpha(ui: &TreeTester<Menus>) -> Option<f32> {
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::PushLayer { alpha, .. } if *alpha < 1. => Some(*alpha),
            _ => None,
        })
}

#[test]
fn reopening_reuses_the_panel_and_samples_opacity_without_layout() {
    let mut ui = TreeTester::new(Menus::default());
    ui.click("Actions");
    let panel = ui
        .semantics()
        .node_by_role(SemanticRole::Menu, "Actions", None)
        .unwrap()
        .id;
    let item = ui
        .semantics()
        .node_by_role(SemanticRole::MenuItem, "Duplicate", None)
        .unwrap()
        .id;
    let declarations = ui.view().declarations;
    // The first nontransparent frame records the panel's child scenes.
    ui.advance(Duration::from_millis(10));
    ui.advance(Duration::from_millis(40));
    let entry = alpha(&ui).expect("entrance fade");
    assert!(entry > 0. && entry < 1.);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 1);
    assert_eq!(ui.view().declarations, declarations);
    assert!(ui.frame_pending());

    ui.press_key("Escape");
    assert_eq!(alpha(&ui), Some(entry));
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Menu, "Actions", None)
            .is_none()
    );
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target: item })
    );
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Focus { target: item })
    );
    ui.advance(Duration::from_millis(35));
    let exit = alpha(&ui).expect("exit fade");
    assert!(exit > 0. && exit < entry);

    ui.click("Actions");
    assert_eq!(alpha(&ui), Some(exit));
    assert_eq!(
        ui.semantics()
            .node_by_role(SemanticRole::Menu, "Actions", None)
            .unwrap()
            .id,
        panel
    );
    assert_eq!(
        ui.semantics()
            .node_by_role(SemanticRole::MenuItem, "Duplicate", None)
            .unwrap()
            .id,
        item
    );

    ui.advance(Duration::from_millis(140));
    assert!(alpha(&ui).is_none());
    assert!(ui.source.animation_deadline().is_none());
    assert!(!ui.frame_pending());
    ui.press_key("Escape");
    ui.advance(Duration::from_millis(140));
    assert!(ui.source.animation_deadline().is_none());
    ui.click("Actions");
    assert_ne!(
        ui.semantics()
            .node_by_role(SemanticRole::MenuItem, "Duplicate", None)
            .unwrap()
            .id,
        item
    );
}

#[test]
fn reduced_motion_closes_a_fading_menu_immediately() {
    let mut ui = TreeTester::new(Menus::default());
    ui.click("Actions");
    ui.advance(Duration::from_millis(50));
    ui.press_key("Escape");
    assert!(alpha(&ui).is_some());
    ui.source
        .handle_event(UiEvent::WindowMetrics(WindowMetrics {
            reduced_motion: true,
            ..WindowMetrics::default()
        }));
    ui.frame();
    assert!(alpha(&ui).is_none());
    assert!(ui.source.animation_deadline().is_none());
    ui.click("Actions");
    assert!(alpha(&ui).is_none());
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::Menu, "Actions", None)
            .is_some()
    );
}
