use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole, SemanticToggleState};
use plico_tree::TreeTester;

fn page(page: Page) -> TreeTester<RetainedGallery> {
    let mut gallery = RetainedGallery::default();
    gallery.shell.navigation.go(page);
    let mut tester = TreeTester::new(gallery);
    tester.resize(1600, 1000);
    tester
}

fn activate(tester: &mut TreeTester<RetainedGallery>, role: SemanticRole, label: &str) {
    let target = tester
        .semantics()
        .node_by_role(role, label, None)
        .unwrap()
        .id;
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::Click { target })
    );
    tester.frame();
}

fn set_value(tester: &mut TreeTester<RetainedGallery>, label: &str, value: f64) {
    let target = tester
        .semantics()
        .node_by_role(SemanticRole::Slider, label, None)
        .unwrap()
        .id;
    assert!(
        tester
            .source
            .handle_semantic_action(SemanticAction::SetNumericValue { target, value })
    );
    tester.frame();
}

#[test]
fn component_kit_updates_feedback_navigation_and_corner_smoothing() {
    let mut tester = page(Page::ComponentKit);
    assert!(tester.has_text("Your changes were saved."));
    tester.click_button("Dismiss notification");
    assert!(!tester.has_text("Your changes were saved."));
    activate(&mut tester, SemanticRole::Button, "Remove Rust");
    assert!(!tester.has_text("Rust"));
    tester.click_button("Clear filters");
    assert!(tester.has_text("Filters cleared"));
    activate(&mut tester, SemanticRole::Button, "Next page");
    assert!(tester.has_text("Page 2 of 1,000,000,000"));
    tester.click_button("Reset examples");
    assert!(tester.has_text("Your changes were saved."));
    assert!(tester.has_text("Page 1 of 1,000,000,000"));

    activate(&mut tester, SemanticRole::Tab, "Corners");
    assert!(tester.has_text("Continuous corners"));
    set_value(&mut tester, "Corner smoothing", 0.35);
    assert!(tester.has_text("Smoothing: 0.35"));

    use plico::drawing::Rect;
    use plico_renderer::{
        ContinuousBox, PaintCommand, corner_shape::corner_shape, style::CornerRadii,
    };
    let scene = tester.scene.flattened();
    let rect = Rect::new(0., 0., 300., 160.);
    let circular = corner_shape(rect, CornerRadii::uniform(28.), 0.);
    let continuous = ContinuousBox {
        rect,
        radius: 28.,
        smoothing: 0.35,
        width: 0.,
    };
    let fills = || {
        scene.commands.iter().filter_map(|command| match command {
            PaintCommand::Fill { shape, .. } => Some(shape),
            _ => None,
        })
    };
    assert!(fills().any(|shape| *shape == circular));
    assert!(fills().any(|shape| shape.continuous_geometry() == Some(continuous)));
}

#[test]
fn cui_workspace_supports_existing_release_controls() {
    let mut tester = page(Page::CuiShowcase);
    for label in [
        "Add a runner",
        "November 2026",
        "Reviewers",
        "Build minutes",
    ] {
        assert!(tester.has_text(label), "missing {label}");
    }
    activate(&mut tester, SemanticRole::Button, "Show registration token");
    assert!(tester.has_text("ck_live_A7y3QZx92M"));
    activate(&mut tester, SemanticRole::Button, "Hide registration token");
    assert!(!tester.has_text("ck_live_A7y3QZx92M"));
    tester.click_button("14:00");
    assert_eq!(
        tester
            .semantics()
            .node_by_role(SemanticRole::Button, "14:00", None)
            .unwrap()
            .states
            .selected,
        Some(true)
    );
    activate(&mut tester, SemanticRole::RadioButton, "Public");
    let semantics = tester.semantics();
    assert_eq!(
        semantics
            .node_by_role(SemanticRole::RadioButton, "Public", None)
            .unwrap()
            .states
            .checked,
        Some(SemanticToggleState::On)
    );

    set_value(&mut tester, "Fail below", 75.);
    assert!(tester.has_text("75%"));
    let semantics = tester.semantics();
    let day = semantics
        .node_by_role(SemanticRole::Button, "17", None)
        .unwrap();
    let [left, top, right, bottom] = day.bounds;
    assert_eq!((right - left, bottom - top), (28., 28.));
    assert_eq!(day.states.selected, Some(true));
    use plico::drawing::Rect;
    use plico_renderer::{PaintCommand, PrimitiveShape};
    let bounds = Rect::new(left.into(), top.into(), right.into(), bottom.into());
    assert!(tester.scene.flattened().commands.iter().any(|command| {
        matches!(command, PaintCommand::Fill { transform, shape, .. }
            if matches!(shape.primitive(), Some(PrimitiveShape::RoundedRect(rect))
                if rect.radii().as_single_radius() == Some(14.)
                    && transform.transform_rect_bbox(rect.rect()) == bounds))
    }));
}

#[test]
fn cui_reselecting_the_active_segment_keeps_layout_and_text_geometry() {
    let mut tester = page(Page::CuiShowcase);
    let before = tester
        .semantics()
        .node_by_role(SemanticRole::RadioButton, "Team only", None)
        .unwrap()
        .clone();
    assert_eq!(before.states.selected, Some(true));
    activate(&mut tester, SemanticRole::RadioButton, "Team only");
    let after = tester
        .semantics()
        .node_by_role(SemanticRole::RadioButton, "Team only", None)
        .unwrap()
        .clone();
    assert_eq!((after.id, after.bounds), (before.id, before.bounds));
    assert_eq!(tester.source.tree.last_layout_runs(), 0);
}

#[test]
fn sakuga_gallery_mounts_all_eleven_studies_and_keeps_checkbox_interactive() {
    let mut tester = page(Page::SakugaVfx);
    for label in [
        "Button", "Switch", "Slider", "Checkbox", "Radio", "Input", "Tabs", "Progress", "Rating",
        "Toast", "Tooltip",
    ] {
        assert!(tester.text_bounds(label).is_some(), "missing {label}");
    }
    activate(&mut tester, SemanticRole::CheckBox, "Remember me");
    assert_eq!(
        tester
            .semantics()
            .node_by_role(SemanticRole::CheckBox, "Remember me", None)
            .unwrap()
            .states
            .checked,
        Some(SemanticToggleState::On)
    );
}
