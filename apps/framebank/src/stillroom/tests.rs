use super::*;
use plico_tree::{Size, TreeTester};

#[test]
fn stillroom_opens_toggles_immersive_and_returns_to_wall() {
    let assets = crate::media::samples().unwrap();
    let mut t = TreeTester::with_viewport(
        Library::new(assets, false, Design::Stillroom),
        Size::new(1280., 850.),
    );
    assert!(t.view().selected.is_none());
    t.click("Quiet elevations");
    assert_eq!(t.view().selected, Some(1));
    assert!(!t.view().stillroom.immersive);

    let node = t.find("Toggle immersive zoom").unwrap();
    assert!(
        node.bounds[2] > node.bounds[0] && node.bounds[3] > node.bounds[1],
        "expected non-empty bounds, got {:?}",
        node.bounds
    );
    t.click("Toggle immersive zoom");
    assert!(t.view().stillroom.immersive);

    t.click("Back to library");
    assert!(t.view().selected.is_none());
    assert!(!t.view().stillroom.immersive);
}

#[test]
fn framebank_filters_favorites_and_inspects_assets() {
    let assets = crate::media::samples().unwrap();
    let mut t = TreeTester::with_viewport(
        Library::new(assets, false, Design::Framebank),
        Size::new(1280., 850.),
    );
    t.click("Quiet elevations");
    assert_eq!(t.view().selected, Some(1));
    assert!(t.has_text("FILE DETAILS"));
    t.click("Add to favorites");
    assert!(t.view().assets[0].favorite);
    t.click("Library");
    assert!(t.view().selected.is_none());
}

#[test]
fn framebank_pan_buttons_move_the_zoomed_photo_and_reset_restores_fit() {
    use plico_tree::widgets::ImageAssetWidget;

    let assets = crate::media::samples().unwrap();
    let mut library = Library::new(assets, false, Design::Framebank);
    library.select(1);
    let mut t = TreeTester::with_viewport(library, Size::new(1280., 850.));
    let photo = t
        .source
        .tree
        .find_widget::<ImageAssetWidget>(|_| true)
        .unwrap();
    let fit = t.source.tree.rect_of(photo).unwrap();

    for _ in 0..3 {
        t.click("Zoom in");
    }
    let zoomed = t.source.tree.rect_of(photo).unwrap();
    assert!(zoomed.width() > fit.width());

    t.click("Pan right");
    let right = t.source.tree.rect_of(photo).unwrap();
    assert!(right.x0 < zoomed.x0);
    assert!((right.width() - zoomed.width()).abs() < 1e-3);

    t.click("Pan left");
    let centered = t.source.tree.rect_of(photo).unwrap();
    assert!((centered.x0 - zoomed.x0).abs() < 1e-3);

    t.click("Reset zoom to fit");
    assert_eq!(t.source.tree.rect_of(photo), Some(fit));
    assert!(t.find("Pan right").is_none());
}

#[test]
fn stillroom_switches_inspector_panes_and_navigates_the_filtered_filmstrip() {
    let mut library = Library::new(crate::media::samples().unwrap(), false, Design::Stillroom);
    library.filter = Filter::Photo;
    library.select(1);
    let mut t = TreeTester::with_viewport(library, Size::new(1280., 850.));

    assert!(t.find("Previous asset").unwrap().disabled);
    t.click("Similar");
    assert!(t.view().related);
    assert!(t.has_text("Closest palettes"));
    assert!(!t.has_text("Colors"));

    // The second built-in sample is a video and is excluded by the photo filter.
    assert!(t.find("Into the still").is_none());
    t.click("Next asset");
    assert_eq!(t.view().selected, Some(3));
    assert!(t.has_text("Closest palettes"));
    t.click("Previous asset");
    assert_eq!(t.view().selected, Some(1));

    t.click("Info");
    assert!(t.has_text("Colors"));
    t.click("Copy palette");
    assert!(
        matches!(t.view().effects.back(), Some(Effect::Copy(palette)) if palette.starts_with('#'))
    );
}

#[test]
fn stillroom_wall_packs_different_aspect_ratios_by_column() {
    let assets = crate::media::samples().unwrap();
    let first = &assets[0];
    let second = &assets[1];
    let first_label = first.title.clone();
    let second_label = second.title.clone();
    let expected_ratio =
        |asset: &Asset| (asset.dimensions.1 as f32 / asset.dimensions.0 as f32).clamp(0.45, 1.45);
    let ratios = [expected_ratio(first), expected_ratio(second)];
    let t = TreeTester::with_viewport(
        Library::new(assets, false, Design::Stillroom),
        Size::new(1280., 850.),
    );
    let first = t.find(&first_label).unwrap().bounds;
    let second = t.find(&second_label).unwrap().bounds;

    assert!(second[0] > first[0]);
    assert_eq!(first[1], second[1]);
    for (bounds, ratio) in [first, second].into_iter().zip(ratios) {
        let actual = (bounds[3] - bounds[1]) / (bounds[2] - bounds[0]);
        assert!((actual - ratio).abs() < 0.01);
    }
}

#[test]
fn stillroom_reverses_the_photo_flight_and_restores_the_wall_scroll() {
    use plico_renderer::{GesturePhase, Modifiers, Point, UiEvent, WheelDeltaMode, WheelEvent};
    use std::time::Duration;

    let library = Library::new(crate::media::samples().unwrap(), false, Design::Stillroom);
    let mut t = TreeTester::with_viewport(library, Size::new(900., 600.));
    t.source.dispatch(
        &mut t.text,
        UiEvent::Wheel(WheelEvent {
            position: Point { x: 300., y: 220. },
            delta_x: 0.,
            delta_y: 180.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }),
    );
    t.frame();
    let label = "Road to red rock";
    let before = t.find(label).unwrap().bounds;
    t.click(label);
    assert!(t.frame_pending());
    t.advance(Duration::from_millis(60));
    t.click("Back to library");
    assert!(t.view().selected.is_none());
    assert!(t.frame_pending());
    assert_eq!(t.find(label).unwrap().bounds, before);
    assert!(t.settle_for(120, Duration::from_millis(16)));
    assert_eq!(t.find(label).unwrap().bounds, before);
}
