use std::time::Duration;

use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, PointerButton, PointerEvent, PointerPhase,
    SemanticAction, SemanticRole, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::{Size, TreeTester};

fn patterns() -> TreeTester<RetainedGallery> {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::Patterns);
    TreeTester::with_viewport(view, Size::new(1420., 3600.))
}

fn activate(test: &mut TreeTester<RetainedGallery>, role: SemanticRole, label: &str) {
    let id = test.semantics().node_by_role(role, label, None).unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: id })
    );
    test.frame();
}

fn point(test: &TreeTester<RetainedGallery>, label: &str) -> Point {
    let [left, top, right, bottom] = test.find(label).unwrap().bounds;
    Point {
        x: f64::from((left + right) * 0.5),
        y: f64::from((top + bottom) * 0.5),
    }
}

fn drag(test: &mut TreeTester<RetainedGallery>, from: Point, to: Point) {
    for (phase, position) in [
        (PointerPhase::Down, from),
        (PointerPhase::Move, to),
        (PointerPhase::Up, to),
    ] {
        let event = PointerEvent {
            phase,
            position,
            button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            buttons: u32::from(phase != PointerPhase::Up),
            modifiers: Modifiers::empty(),
            properties: Default::default(),
        };
        test.source
            .dispatch(&mut test.text, UiEvent::Pointer(event));
        test.frame();
    }
}

#[test]
fn patterns_uses_retained_controls_and_routes() {
    let mut test = patterns();
    assert!(test.has_text("Desktop patterns"));
    assert!(test.find("Project files").is_some());
    assert!(test.find("Recent builds").is_some());
    activate(&mut test, SemanticRole::Tab, "Details");
    assert!(test.has_text("Each tab reports its selected state to assistive technology."));
    activate(&mut test, SemanticRole::Button, "Toast");
    assert!(test.has_text("Saved 1 times"));
    activate(&mut test, SemanticRole::Link, "Open the workspace");
    assert_eq!(test.view().shell.navigation.page(), Page::Workspace);
}

#[test]
fn patterns_drops_release_notes_and_refreshes_after_a_pull() {
    let mut test = patterns();
    let origin = point(&test, "Release notes");
    let target = point(&test, "Drop a label here");
    drag(&mut test, origin, target);
    assert!(!test.has_text("Drop a label here"));

    let from = point(&test, "Item 1");
    let to = Point {
        x: from.x,
        y: from.y + 75.,
    };
    drag(&mut test, from, to);
    assert!(test.has_text("Refreshing…"));
    test.advance(Duration::from_millis(1100));
    assert!(!test.has_text("Refreshing…"));
}

#[test]
fn horizontal_scroll_snaps_once_after_the_gesture() {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::Patterns);
    let mut test = TreeTester::with_viewport(view, Size::new(900., 3600.));
    let start = test.text_bounds("Page 2").unwrap().x0;
    let p = point(&test, "Snap pages");
    let response = test.source.dispatch(
        &mut test.text,
        UiEvent::Wheel(WheelEvent {
            position: p,
            delta_x: 134.,
            delta_y: 0.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }),
    );
    test.frame();
    let after_wheel = test.text_bounds("Page 2").unwrap().x0;
    assert!(
        after_wheel < start,
        "pointer {p:?}, start {start}, wheel {after_wheel}, response {response:?}"
    );
    test.advance(Duration::from_millis(140));
    let end = test.text_bounds("Page 2").unwrap().x0;
    assert!((start - end - 212.).abs() < 1., "start {start}, end {end}");
}
