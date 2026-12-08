use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    FrameSource, Modifiers, Point, PointerButton, PointerEvent, PointerPhase, SemanticAction,
    SemanticRole, SemanticToggleState, UiEvent,
};
use plico_tree::{Size, TreeTester};

#[test]
fn motion_wall_resumes_its_clock_and_supports_manual_interaction() {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::MotionWall);
    let mut test = TreeTester::with_viewport(view, Size::new(1470., 950.));
    assert!(test.has_text("Motion Wall"));
    assert!(test.frame_pending());
    assert!(test.has_text("74.2"));
    assert!(test.has_text("Canyon"));
    let level = |test: &TreeTester<RetainedGallery>| {
        test.semantics()
            .node_by_role(SemanticRole::Slider, "Output level", None)
            .unwrap()
            .numeric_value
    };
    let contrast = |test: &TreeTester<RetainedGallery>| {
        test.semantics()
            .node_by_role(SemanticRole::CheckBox, "Check contrast", None)
            .unwrap()
            .states
            .checked
    };
    assert_eq!(level(&test), Some(66.));
    assert_eq!(contrast(&test), Some(SemanticToggleState::On));
    test.advance(Duration::from_millis(1710));
    assert!(test.has_text("Canyon"));
    assert_eq!(level(&test), Some(86.));
    test.advance(Duration::from_millis(150));
    assert!(test.has_text("Mira Chen"));
    test.advance(Duration::from_millis(1860));
    assert!(test.has_text("Alpine"));
    assert!(test.has_text("Access verified"));
    assert!(!test.has_text("74.2"));

    test.click_toggle("Play animations");
    assert_eq!(contrast(&test), Some(SemanticToggleState::Off));
    test.click("Builds");
    test.advance(Duration::from_millis(300));
    test.click("Free 3.8 GB");
    test.advance(Duration::from_millis(1450));
    assert!(test.has_text("70.4"));
    test.click_toggle("Check contrast");
    test.click("Add seat");
    test.click("Next photo ›");
    test.advance(Duration::from_millis(4500));
    assert!(test.settle_for(120, Duration::from_millis(16)));
    assert_eq!(contrast(&test), Some(SemanticToggleState::On));
    assert!(test.has_text("4"));
    assert!(test.has_text("Alpine"));
    assert!(!test.has_text("Access verified"));
    let review = test.find("Review layout").unwrap();
    let contrast_bounds = test.find("Check contrast").unwrap().bounds;
    assert!(review.bounds[3] < contrast_bounds[1]);

    test.click_toggle("Play animations");
    assert!(test.frame_pending());
    assert!(test.has_text("74.2"));
}

#[test]
fn presentation_fills_the_window_and_can_reflow_the_wall() {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::MotionWall);
    view.motion_wall.presentation = true;
    let mut test = TreeTester::with_viewport(view, Size::new(1280., 800.));
    assert!(test.has_text("Plico Gallery"));
    assert!(test.find("Play animations").is_none());

    let storage = test.text_bounds("Storage").unwrap();
    let plan = test.text_bounds("Studio plan").unwrap();
    assert!((storage.y0 - plan.y0).abs() < 100.);
    assert!(plan.x0 > storage.x0);
    test.resize(500, 800);
    let plan = test.text_bounds("Studio plan").unwrap();
    assert!(plan.y0 > storage.y0);
    test.source
        .tree
        .set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
    test.frame();
    assert!(!test.frame_pending());
    assert!(test.has_text("74.2"));
}

#[test]
fn price_roll_moves_by_fractional_pixels_at_120_hz() {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::MotionWall);
    view.shell.navigation.collapsed = true;
    let mut test = TreeTester::with_viewport(view, Size::new(1470., 950.));
    test.click_toggle("Play animations");
    let yearly = test.find("Yearly").unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: yearly })
    );
    test.frame();

    let mut samples = Vec::new();
    for _ in 0..30 {
        test.advance(Duration::from_nanos(8_333_333));
        samples.push(test.text_bounds("$24").unwrap());
    }
    assert!(samples.windows(2).all(|pair| pair[0].x0 == pair[1].x0));
    assert!(samples.windows(2).any(|pair| {
        let distance = (pair[0].y0 - pair[1].y0).abs();
        distance > 0. && distance < 1.
    }));
}

#[test]
fn publish_requires_a_continuous_hold() {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::MotionWall);
    view.shell.navigation.collapsed = true;
    let mut test = TreeTester::with_viewport(view, Size::new(1470., 990.));
    test.click_toggle("Play animations");
    let [left, top, right, bottom] = test.find("Hold to publish").unwrap().bounds;
    let position = Point {
        x: f64::from((left + right) * 0.5),
        y: f64::from((top + bottom) * 0.5),
    };
    let send = |test: &mut TreeTester<RetainedGallery>, phase| {
        test.source.dispatch(
            &mut test.text,
            UiEvent::Pointer(PointerEvent {
                phase,
                position,
                button: Some(PointerButton::Primary),
                buttons: u32::from(phase == PointerPhase::Down),
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }),
        );
        test.frame();
    };
    send(&mut test, PointerPhase::Down);
    test.advance(Duration::from_millis(400));
    send(&mut test, PointerPhase::Up);
    assert!(!test.has_text("Published ✓"));
    send(&mut test, PointerPhase::Down);
    test.advance(Duration::from_millis(850));
    assert!(test.has_text("Published ✓"));
    send(&mut test, PointerPhase::Up);
}
