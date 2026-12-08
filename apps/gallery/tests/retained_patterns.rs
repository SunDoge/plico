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
    assert_eq!(test.text_bounds("Page 2").unwrap().x0, after_wheel);
    test.advance(Duration::from_millis(10));
    assert!(
        test.frame_pending(),
        "the snap should start after the quiet interval"
    );

    test.advance(Duration::from_millis(80));
    let halfway = test.text_bounds("Page 2").unwrap().x0;
    assert!(halfway < after_wheel && halfway > start - 212.);
    test.advance(Duration::from_millis(80));
    let end = test.text_bounds("Page 2").unwrap().x0;
    assert!((start - end - 212.).abs() < 1., "start {start}, end {end}");
    test.advance(Duration::from_millis(160));
    assert_eq!(test.text_bounds("Page 2").unwrap().x0, end);
}

#[test]
fn patterns_radios_keep_distinct_stable_identity_across_theme_change() {
    let mut test = patterns();
    let ids = |test: &TreeTester<RetainedGallery>| {
        ["Small", "Medium", "Large"].map(|label| {
            test.semantics()
                .node_by_role(SemanticRole::RadioButton, label, None)
                .unwrap()
                .id
        })
    };
    let before = ids(&test);
    assert!(before[0] != before[1] && before[1] != before[2] && before[0] != before[2]);
    test.click_toggle("Dark theme");
    assert_eq!(ids(&test), before);
}

#[test]
fn collapsing_patterns_keeps_controls_in_viewport_and_navigation_identity_stable() {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::Patterns);
    let mut test = TreeTester::with_viewport(view, Size::new(1120., 820.));
    let motion_id = |test: &TreeTester<RetainedGallery>| {
        test.semantics()
            .node_by_role(SemanticRole::TreeItem, "Motion", None)
            .unwrap()
            .id
    };
    let heading =
        |test: &TreeTester<RetainedGallery>| test.text_bounds("Workspace / Gallery").unwrap().x0;
    let target = motion_id(&test);
    assert!(test.find("Toast").unwrap().bounds[2] <= 1120.);
    let expanded = heading(&test);
    activate(&mut test, SemanticRole::Button, "Toggle navigation");
    test.advance(Duration::from_millis(100));
    let intermediate = heading(&test);
    test.advance(Duration::from_millis(250));
    let collapsed = heading(&test);
    assert!(test.find("Toast").unwrap().bounds[2] <= 1120.);
    assert!(test.find("Dark theme").unwrap().bounds[2] <= 1120.);
    assert!(
        expanded > intermediate && intermediate > collapsed,
        "{expanded}, {intermediate}, {collapsed}"
    );
    assert_eq!(motion_id(&test), target);
    activate(&mut test, SemanticRole::TreeItem, "Motion");
    assert!(test.has_text("Motion studies"));
    activate(&mut test, SemanticRole::Button, "Toggle navigation");
    test.advance(Duration::from_millis(400));
    assert_eq!(motion_id(&test), target);
}

#[test]
fn patterns_native_transfer_uses_tree_source() {
    use plico::{
        DropAction, DropData, DropFormat, NativeDragEvent, NativeDragOffer, NativeDragOutcome,
        NativeDrop, transfer,
    };

    let mut test = patterns();
    let origin = point(&test, "Drag to another app");
    let target = point(&test, "Drop text, files, HTML or PNG");
    let (width, height) = test.viewport_size();
    assert!(
        origin.y < f64::from(height) && target.y < f64::from(height) && target.x < f64::from(width),
        "{origin:?} {target:?}"
    );
    let send = |test: &mut TreeTester<RetainedGallery>, phase, position| {
        test.source.dispatch(
            &mut test.text,
            UiEvent::Pointer(PointerEvent {
                phase,
                position,
                button: (phase == PointerPhase::Down).then_some(PointerButton::Primary),
                buttons: 1,
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }),
        )
    };
    send(&mut test, PointerPhase::Down, origin);
    let request = send(
        &mut test,
        PointerPhase::Move,
        Point {
            x: origin.x + 8.,
            ..origin
        },
    )
    .start_native_drag
    .unwrap_or_else(|| panic!("no native drag request at {origin:?}"));
    assert_eq!(request.data.formats(), [transfer::TEXT, transfer::HTML]);
    assert_eq!(
        request.data.read(transfer::TEXT).unwrap(),
        b"Release notes from Plico"
    );

    let offer = NativeDragOffer {
        id: 1,
        position: Some([target.x, target.y]),
        formats: vec![DropFormat::Text],
        proposed_action: Some(DropAction::Copy),
    };
    let dispatch = |test: &mut TreeTester<RetainedGallery>, event| {
        test.source
            .dispatch(&mut test.text, UiEvent::NativeDrag(event))
    };
    let hover = dispatch(&mut test, NativeDragEvent::Hover(offer.clone()));
    assert_eq!(
        hover.native_drop.unwrap().formats,
        [DropFormat::Text],
        "{target:?}"
    );
    test.frame();
    assert!(test.has_text("Release to import"));
    dispatch(&mut test, NativeDragEvent::RequestDrop(offer));
    dispatch(
        &mut test,
        NativeDragEvent::Drop {
            id: 1,
            drop: Some(NativeDrop {
                data: vec![DropData::Text("Imported notes".into())],
                action: Some(DropAction::Copy),
            }),
        },
    );
    dispatch(
        &mut test,
        NativeDragEvent::Finished {
            id: request.id,
            outcome: NativeDragOutcome::Dropped(Some(DropAction::Copy)),
        },
    );
    test.frame();
    assert!(test.has_text("Imported notes"));
    assert!(test.has_text("Release notes sent"));
}
