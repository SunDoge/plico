use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, Modifiers, SemanticAction, SemanticRole, UiEvent,
};
use plico_tree::{Size, TreeTester};

fn motion() -> TreeTester<RetainedGallery> {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(Page::Motion);
    TreeTester::with_viewport(gallery, Size::new(1200., 1450.))
}

fn geometry(ui: &TreeTester<RetainedGallery>, label: &str) -> (u64, [f32; 4]) {
    let snap = ui.semantics();
    let node = snap.node_by_role(SemanticRole::Group, label, None).unwrap();
    (node.id, node.bounds)
}

fn width(bounds: [f32; 4]) -> f32 {
    bounds[2] - bounds[0]
}

#[test]
fn shared_tile_keeps_identity_when_retargeted_and_layout_has_intermediate_geometry() {
    let mut ui = motion();
    let (id, start) = geometry(&ui, "Shared element");
    let initial_width = width(start);
    assert!((initial_width - 84.).abs() < 0.01);
    ui.click_button("Move element");
    assert_eq!(geometry(&ui, "Shared element"), (id, start));
    ui.advance(Duration::from_millis(120));
    let (mid_id, middle) = geometry(&ui, "Shared element");
    assert_eq!(mid_id, id);
    assert!(middle[0] > start[0]);
    assert!(width(middle) > initial_width);
    ui.click_button("Move element");
    assert_eq!(geometry(&ui, "Shared element"), (id, middle));
    ui.advance(Duration::from_secs(1));
    assert_eq!(geometry(&ui, "Shared element"), (id, start));

    let (_, compact) = geometry(&ui, "Animated layout");
    ui.click_button("Animate layout");
    ui.advance(Duration::from_millis(120));
    let (_, halfway) = geometry(&ui, "Animated layout");
    ui.advance(Duration::from_millis(120));
    let (_, expanded) = geometry(&ui, "Animated layout");
    assert!((width(compact) - 200.).abs() < 0.01);
    assert!((width(expanded) - 320.).abs() < 0.01);
    assert!(width(compact) < width(halfway) && width(halfway) < width(expanded));
}

#[test]
fn timeline_supports_pause_scrub_reverse_and_restart() {
    let mut ui = motion();
    ui.advance(Duration::from_millis(200));
    ui.click_button("Pause");
    assert!(ui.has_text("200 / 870 ms"));
    ui.advance(Duration::from_millis(300));
    assert!(ui.has_text("200 / 870 ms"));
    let target = ui
        .semantics()
        .node_by_role(SemanticRole::Slider, "Playback position", None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::SetNumericValue { target, value: 0.5 })
    );
    ui.frame();
    assert!(ui.has_text("435 / 870 ms"));

    ui.click_button("Reverse");
    ui.click_button("Play");
    ui.advance(Duration::from_millis(120));
    assert!(ui.has_text("315 / 870 ms"));
    ui.click_button("Reverse");
    ui.click_button("Restart");
    assert!(ui.has_text("0 / 870 ms"));
    ui.advance(Duration::from_millis(120));
    assert!(ui.has_text("120 / 870 ms"));
}

#[test]
fn history_shortcuts_restore_motion_page_and_shader_preference() {
    let mut ui = motion();
    ui.click_button("Pause shader");
    assert!(ui.has_text("Resume shader"));

    ui.source
        .update(|view| view.shell.navigation.go(Page::Workspace));
    ui.frame();
    assert_eq!(ui.view().shell.navigation.page(), Page::Workspace);
    let navigate = |ui: &mut TreeTester<RetainedGallery>, key| {
        let event = UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, Modifiers::empty()));
        assert!(ui.source.dispatch(&mut ui.text, event).handled);
        ui.frame();
    };
    navigate(&mut ui, "BrowserBack");
    assert_eq!(ui.view().shell.navigation.page(), Page::Motion);
    assert!(ui.has_text("Resume shader"));
    navigate(&mut ui, "BrowserForward");
    assert_eq!(ui.view().shell.navigation.page(), Page::Workspace);
}

#[test]
fn spring_overshoots_and_reduced_motion_places_share_tile_immediately() {
    let mut ui = motion();
    ui.click_button("Animate spring");
    ui.advance(Duration::from_millis(286));
    assert!(width(geometry(&ui, "Spring width").1) > 320.);
    ui.advance(Duration::from_secs(2));
    assert!((width(geometry(&ui, "Spring width").1) - 320.).abs() < 0.01);

    ui.source
        .tree
        .set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
    ui.source.request_rebuild();
    ui.frame();
    let (id, left) = geometry(&ui, "Shared element");
    ui.click_button("Move element");
    let (moved, right) = geometry(&ui, "Shared element");
    assert_eq!(id, moved);
    assert!(right[0] > left[0]);
    assert!((width(right) - 120.).abs() < 0.01);
}

#[test]
fn expanded_motion_card_fits_compact_viewport_with_large_text() {
    for viewport_width in [640., 920.] {
        let mut gallery = RetainedGallery::default();
        gallery.shell.large = true;
        gallery.shell.navigation.go(Page::Motion);
        let mut ui = TreeTester::with_viewport(gallery, Size::new(viewport_width, 780.));
        ui.click_button("Animate layout");
        ui.advance(Duration::from_millis(240));

        let (_, bounds) = geometry(&ui, "Animated layout");
        assert!(bounds.iter().all(|value| value.is_finite()));
        assert_eq!(width(bounds), 320.);
        assert!(bounds[0] >= 0. && bounds[2] <= viewport_width, "{bounds:?}");

        let tree = &ui.source.tree;
        let mut mounted = vec![tree.root()];
        while let Some(id) = mounted.pop() {
            if let Some(rect) = tree.rect_of(id) {
                assert!(rect.is_finite(), "{rect:?}");
            }
            mounted.extend(tree.mounted_children(id));
        }
    }
}
