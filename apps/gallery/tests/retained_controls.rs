//! Retained frame and input-geometry contracts for the interactive Controls page.

use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    FrameSource, PointerButton, PointerPhase, SemanticAction, SemanticNode, SemanticRole,
};

#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use plico_tree::{Size, TreeTester};

type Driver = TreeTester<RetainedGallery>;

fn controls(width: f32, large: bool) -> Driver {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Controls);
    gallery.shell.large = large;
    TreeTester::with_viewport(gallery, Size::new(width, 780.))
}

fn named(ui: &Driver, role: SemanticRole, label: &str) -> SemanticNode {
    ui.semantics()
        .node_by_role(role, label, None)
        .unwrap()
        .clone()
}

#[test]
fn clean_frame_reuses_nodes_and_palette_changes_repaint_without_layout() {
    let mut ui = controls(920., false);
    assert!(ui.settle_for(90, Duration::from_millis(16)));
    let increment = named(&ui, SemanticRole::Button, "Increment").id;
    ui.source.request_rebuild();
    ui.frame();
    assert_eq!(ui.source.tree.last_created_nodes(), 0);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 0);

    ui.source.update(|view| view.shell.dark = true);
    ui.frame();
    ui.advance(Duration::from_millis(32));
    assert_eq!(named(&ui, SemanticRole::Button, "Increment").id, increment);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert!(ui.source.tree.last_paint_runs() > 0);
}

#[test]
fn normal_and_large_controls_fit_at_supported_widths() {
    for width in [640., 920.] {
        for large in [false, true] {
            let ui = controls(width, large);
            let tree = &ui.source.tree;
            let mut mounted = vec![tree.root()];
            while let Some(id) = mounted.pop() {
                if let Some(rect) = tree.rect_of(id) {
                    assert!(rect.is_finite(), "{rect:?}");
                }
                mounted.extend(tree.mounted_children(id));
            }
            for (role, label) in [
                (SemanticRole::Button, "Increment"),
                (SemanticRole::Switch, "Notifications"),
                (SemanticRole::CheckBox, "Save automatically"),
            ] {
                let [left, top, right, bottom] = named(&ui, role, label).bounds;
                assert!(left >= 0. && right <= width && right > left, "{label}");
                let minimum = f32::from(ui.view().shell.theme().metrics.space(4));
                assert!(bottom - top >= minimum - 0.1, "{label}: {top}–{bottom}");
            }
        }
    }
}

#[test]
fn prepare_for_event_commits_updated_geometry_before_pointer_dispatch() {
    let mut ui = controls(920., false);
    let disabled = named(&ui, SemanticRole::Button, "Disabled").id;
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target: disabled })
    );
    let before = named(&ui, SemanticRole::RadioButton, "Nightly").bounds;
    let target = named(&ui, SemanticRole::CheckBox, "Large text").id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Click { target })
    );
    ui.source.prepare_for_event(&mut ui.text).unwrap();
    let after = named(&ui, SemanticRole::RadioButton, "Nightly").bounds;
    assert!(after[3] - after[1] > before[3] - before[1]);
}

#[test]
fn pointer_cancel_after_press_does_not_activate_on_release() {
    let mut ui = controls(920., false);
    let [left, top, right, bottom] = named(&ui, SemanticRole::Button, "Increment").bounds;
    let position = plico_renderer::Point {
        x: f64::from((left + right) * 0.5),
        y: f64::from((top + bottom) * 0.5),
    };
    for phase in [PointerPhase::Down, PointerPhase::Cancel, PointerPhase::Up] {
        let event = pointer_events::event(
            phase,
            position,
            Some(PointerButton::Primary),
            u32::from(phase == PointerPhase::Down),
            plico::Modifiers::empty(),
        );
        ui.source.dispatch(&mut ui.text, event);
    }
    ui.frame();
    assert_eq!(
        serde_json::to_value(ui.view().scenario_state()).unwrap()["count"],
        0
    );
}
