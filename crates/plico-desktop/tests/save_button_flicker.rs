//! Hovering and saving keep the Workspace action row stable in the presented Scene.
#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;

use std::time::Duration;

use gallery::retained_gallery::RetainedGallery;
use plico_renderer::{
    FrameSource, Modifiers, PaintCommand, Point, PointerPhase, Scene, SemanticNode, SemanticRole,
};
use plico_tree::{Size, TreeTester};

const ACTIONS: [&str; 3] = ["Save changes", "Reset changes", "Archive project"];

fn workspace(dirty: bool) -> TreeTester<RetainedGallery> {
    let mut gallery = RetainedGallery::default();
    gallery.workspace.projects[0].draft.autosave = dirty;
    TreeTester::with_viewport(gallery, Size::new(1120., 820.))
}

fn actions(ui: &TreeTester<RetainedGallery>) -> [SemanticNode; 3] {
    let snapshot = ui.semantics();
    ACTIONS.map(|label| {
        snapshot
            .node_by_role(SemanticRole::Button, label, None)
            .unwrap()
            .clone()
    })
}

fn move_pointer(ui: &mut TreeTester<RetainedGallery>, position: Point) {
    ui.source.dispatch(
        &mut ui.text,
        pointer_events::event(PointerPhase::Move, position, None, 0, Modifiers::empty()),
    );
    ui.frame();
}

fn center([left, top, right, bottom]: [f32; 4]) -> Point {
    Point {
        x: f64::from((left + right) * 0.5),
        y: f64::from((top + bottom) * 0.5),
    }
}

fn glyph_counts(scene: &Scene) -> (usize, usize) {
    scene
        .flattened()
        .commands
        .iter()
        .fold((0, 0), |(runs, count), command| match command {
            PaintCommand::GlyphRun { glyphs, .. } => (runs + 1, count + glyphs.len()),
            _ => (runs, count),
        })
}

#[test]
fn pointer_hover_and_save_keep_action_geometry_and_glyphs() {
    let mut ui = workspace(true);
    let original = actions(&ui).map(|node| (node.id, node.bounds));
    let glyphs = glyph_counts(&ui.scene);
    assert!(glyphs.0 > 0);
    let save = center(original[0].1);
    for tick in 0..12 {
        let position = if tick % 2 == 0 {
            Point {
                x: save.x + f64::from(tick),
                ..save
            }
        } else {
            Point { x: 1100., y: 10. }
        };
        move_pointer(&mut ui, position);
        ui.advance(Duration::from_millis(16));
        assert_eq!(actions(&ui).map(|node| (node.id, node.bounds)), original);
        assert_eq!(glyph_counts(&ui.scene), glyphs, "hover frame {tick}");
    }

    let before = ui.view().workspace.projects[0].clone();
    assert!(!actions(&ui)[0].disabled, "{before:?}");
    ui.click_point(save.x as f32, save.y as f32);
    assert!(
        ui.view().workspace.projects[0].saved.autosave,
        "save at {save:?}: {before:?} -> {:?}",
        ui.view().workspace.projects[0]
    );
    assert!(actions(&ui)[0].disabled);
    for _ in 0..10 {
        ui.advance(Duration::from_millis(16));
        assert_eq!(actions(&ui).map(|node| (node.id, node.bounds)), original);
    }
}

#[test]
fn pointer_sweep_keeps_workspace_actions_in_the_presented_scene() {
    let mut ui = workspace(false);
    let original = actions(&ui).map(|node| (node.id, node.bounds));
    let glyphs = glyph_counts(&ui.scene);
    for step in 0..40 {
        move_pointer(
            &mut ui,
            Point {
                x: 40. + f64::from(step) * 26.,
                y: 80. + f64::from(step % 7) * 90.,
            },
        );
        ui.advance(Duration::from_millis(16));
        assert_eq!(actions(&ui).map(|node| (node.id, node.bounds)), original);
        assert_eq!(glyph_counts(&ui.scene), glyphs);
    }
}

#[test]
fn incremental_workspace_scene_matches_a_cold_tree_on_hover() {
    let mut ui = workspace(true);
    let image = |ui: &TreeTester<RetainedGallery>| {
        plico_shell::renderer::render_to_image(&ui.scene, 1120, 820, ui.source.base_color())
            .unwrap()
    };
    let original = image(&ui);
    let hover = center(actions(&ui)[0].bounds);
    let mut changed = false;
    for index in 0..6 {
        let point = if index % 2 == 0 {
            hover
        } else {
            Point { x: 1100., y: 10. }
        };
        move_pointer(&mut ui, point);
        ui.advance(Duration::from_secs(1));
        let mut fresh = workspace(true);
        move_pointer(&mut fresh, point);
        fresh.advance(Duration::from_secs(1));
        let cached = image(&ui);
        assert!(cached == image(&fresh), "hover frame {index}");
        changed |= cached != original;
    }
    assert!(changed, "hover should affect paint");
}
