use gallery::{Page, retained_gallery::RetainedGallery};
use plico_renderer::{FrameSource, SemanticAction, SemanticRole, SemanticToggleState};
use plico_tree::{Size, TreeTester};

fn diff_viewer() -> TreeTester<RetainedGallery> {
    let mut view = RetainedGallery::default();
    view.shell.navigation.go(Page::DiffViewer);
    TreeTester::with_viewport(view, Size::new(1120., 740.))
}

#[test]
fn retained_diff_reveals_context_and_handles_selection_and_review() {
    let mut test = diff_viewer();
    assert!(test.has_text("  let timeout = config.timeout;"));
    assert!(!test.has_text("This route remains unchanged."));
    let gap = test
        .semantics()
        .nodes
        .iter()
        .find_map(|node| {
            let label = node.label.as_deref()?;
            (node.role == SemanticRole::Button && label.ends_with(" unchanged lines"))
                .then_some(node.id)
        })
        .expect("folded range");
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: gap })
    );
    test.frame();
    assert!(test.has_text("This route remains unchanged."));

    let line = test.find("Old line 5").unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: line })
    );
    test.frame();
    assert!(test.has_text("Old lines 5–5"));
    let resolve = test.find("Resolve note").unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: resolve })
    );
    test.frame();
    assert!(!test.has_text("Review the route checks before changing the timeout."));
    assert!(test.has_text("  let response = fetch(config.url);"));
    test.click_button("Keep");
    assert!(!test.has_text("  let response = fetch(config.url);"));
}

#[test]
fn retained_diff_can_switch_layout_and_wrap() {
    let mut test = diff_viewer();
    assert!(test.has_text("  let timeout = config.timeout;"));
    let wrap = test.find("Wrap lines").unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: wrap })
    );
    test.frame();
    assert_eq!(
        test.find("Wrap lines").unwrap().states.checked,
        Some(SemanticToggleState::On)
    );

    let unified = test.find("Unified").unwrap().id;
    assert!(
        test.source
            .handle_semantic_action(SemanticAction::Click { target: unified })
    );
    test.frame();
    assert_eq!(test.find("Unified").unwrap().states.selected, Some(true));
    assert!(test.has_text("  let timeout = config.timeout;"));
}

use std::time::Duration;

use plico_editor::{DiffDocument, DiffLineRange, DiffSide, DiffState, retained_diff};
use plico_renderer::{Modifiers, Point, PointerButton, PointerEvent, PointerPhase, UiEvent};
use plico_tree::{TreeView, Ui};

struct LargeDiff(DiffState);

impl TreeView for LargeDiff {
    fn show(&mut self, ui: &mut Ui<'_>) {
        retained_diff::diff_view(ui, &mut self.0, 160.);
    }
}

fn large_diff() -> TreeTester<LargeDiff> {
    let source: String = (1..=200).map(|n| format!("code({n});\n")).collect();
    let mut state = DiffState::new(DiffDocument::new(source.as_str(), source.as_str()));
    state.expand_unchanged = true;
    state.line_selection = true;
    TreeTester::with_viewport(LargeDiff(state), Size::new(700., 500.))
}

fn gutter_point(test: &TreeTester<LargeDiff>, name: &str) -> Point {
    let [x0, y0, x1, y1] = test.find(name).unwrap().bounds;
    Point {
        x: ((x0 + x1) * 0.5).into(),
        y: ((y0 + y1) * 0.5).into(),
    }
}

fn pointer(
    test: &mut TreeTester<LargeDiff>,
    phase: PointerPhase,
    position: Point,
    mods: Modifiers,
) {
    test.source
        .dispatch(&mut test.text, pointer_event(phase, position, mods));
    test.frame();
}

fn pointer_event(phase: PointerPhase, position: Point, modifiers: Modifiers) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position,
        button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
        buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
        modifiers,
        properties: Default::default(),
    })
}

#[test]
fn gutter_drag_preserves_side_and_anchor_and_shift_extends_selection() {
    let mut test = large_diff();
    let down = gutter_point(&test, "Old line 3");
    let across = gutter_point(&test, "New line 6");
    let back = gutter_point(&test, "Old line 2");
    let plain = Modifiers::empty();
    pointer(&mut test, PointerPhase::Down, down, plain);
    assert!(test.view().0.dragging_lines());
    pointer(&mut test, PointerPhase::Move, across, plain);
    assert_eq!(
        test.view().0.selected_lines(),
        Some(DiffLineRange {
            side: DiffSide::Old,
            start: 2,
            end: 5,
        })
    );
    pointer(&mut test, PointerPhase::Move, back, plain);
    pointer(&mut test, PointerPhase::Up, back, plain);
    assert!(!test.view().0.dragging_lines());
    assert_eq!(
        test.view().0.selected_lines(),
        Some(DiffLineRange {
            side: DiffSide::Old,
            start: 1,
            end: 2,
        })
    );
    let extend = gutter_point(&test, "Old line 5");
    pointer(&mut test, PointerPhase::Down, extend, Modifiers::SHIFT);
    pointer(&mut test, PointerPhase::Up, extend, Modifiers::SHIFT);
    assert_eq!(
        test.view().0.selected_lines(),
        Some(DiffLineRange {
            side: DiffSide::Old,
            start: 1,
            end: 4,
        })
    );
}

#[test]
fn gutter_drag_scrolls_past_overscan_and_releases_capture() {
    let mut test = large_diff();
    let from = gutter_point(&test, "New line 2");
    let outside = Point { x: from.x, y: 270. };
    let plain = Modifiers::empty();
    pointer(&mut test, PointerPhase::Down, from, plain);
    pointer(&mut test, PointerPhase::Move, outside, plain);
    test.advance(Duration::from_millis(500));
    let moved = test.view().0.selected_lines().unwrap();
    assert_eq!(moved.side, DiffSide::New);
    assert_eq!(moved.start, 1);
    assert!(moved.end > 15, "drag stopped at row {}", moved.end);
    assert!(test.view().0.dragging_lines());

    pointer(&mut test, PointerPhase::Up, outside, plain);
    let release = test.view().0.selected_lines();
    assert!(!test.view().0.dragging_lines());
    test.advance(Duration::from_millis(200));
    assert_eq!(test.view().0.selected_lines(), release);
}

#[test]
fn gutter_keeps_both_endpoints_when_events_arrive_in_one_frame() {
    let mut test = large_diff();
    let down = gutter_point(&test, "New line 2");
    let up = gutter_point(&test, "New line 6");
    for (phase, point) in [(PointerPhase::Down, down), (PointerPhase::Up, up)] {
        test.source.dispatch(
            &mut test.text,
            pointer_event(phase, point, Modifiers::empty()),
        );
    }
    test.frame();
    assert_eq!(
        test.view().0.selected_lines(),
        Some(DiffLineRange {
            side: DiffSide::New,
            start: 1,
            end: 5,
        })
    );
    assert!(!test.view().0.dragging_lines());
}
