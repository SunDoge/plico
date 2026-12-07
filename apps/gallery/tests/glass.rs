use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, PaintCommand, Scene, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester};

fn blend_radius(scene: &Scene) -> Option<f32> {
    scene.flattened().commands.iter().find_map(|command| {
        if let PaintCommand::Shader { effect, .. } = command
            && effect.reads_backdrop()
        {
            Some(effect.uniform_words()[4])
        } else {
            None
        }
    })
}

#[test]
fn glass_background_moves_without_layout_and_pause_returns_to_idle() {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::Glass);
    let mut ui = TreeTester::with_viewport(view, Size::new(1120., 820.));
    let initial = ui.text_bounds("SLOW RADIO").unwrap();
    assert!(ui.source.has_anim());
    assert_eq!(blend_radius(&ui.scene), Some(18.));

    ui.advance(Duration::from_secs(1));
    let moved = ui.text_bounds("SLOW RADIO").unwrap();
    assert_ne!(moved.x0, initial.x0);
    assert_eq!(moved.size(), initial.size());
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_created_nodes(), 0);

    ui.click("Move background");
    let paused = ui.text_bounds("SLOW RADIO").unwrap();
    ui.advance(Duration::from_secs(1));
    assert_eq!(ui.text_bounds("SLOW RADIO").unwrap(), paused);
    assert!(!ui.frame_pending());

    let slider = ui
        .semantics()
        .node_by_role(SemanticRole::Slider, "Backdrop blur", None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::SetNumericValue {
                target: slider,
                value: 8.
            })
    );
    ui.frame();
    assert_eq!(blend_radius(&ui.scene), Some(8.));

    ui.click("Blur background");
    assert_eq!(blend_radius(&ui.scene), None);
    ui.click("Blur background");
    assert_eq!(blend_radius(&ui.scene), Some(8.));
}
