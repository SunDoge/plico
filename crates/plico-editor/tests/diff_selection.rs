#[path = "../../../tests/support/pointer.rs"]
mod pointer_events;
use std::time::Duration;

use plico::Modifiers;
use plico_editor::{
    DiffDocument, DiffLayout, DiffLineRange, DiffSide, DiffState, retained_diff::diff_view,
};
use plico_renderer::{
    GesturePhase, Point, PointerButton, PointerPhase, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_tree::{Size, TreeTester, prelude::*};

struct SelectionView {
    diff: DiffState,
    height: f32,
    changes: Vec<Option<DiffLineRange>>,
}

impl TreeView for SelectionView {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let response = column()
            .size_full()
            .show(ui, |ui| diff_view(ui, &mut self.diff, self.height))
            .inner;
        if response.selection_changed {
            self.changes.push(self.diff.selected_lines());
        }
    }
}

fn fixture(
    old: impl Into<String>,
    new: impl Into<String>,
    layout: DiffLayout,
) -> TreeTester<SelectionView> {
    let mut diff = DiffState::new(DiffDocument::new(old.into(), new.into()));
    diff.layout = layout;
    diff.line_selection = true;
    let mut ui = selection_fixture(diff, 200., Size::new(640., 320.));
    settle(&mut ui);
    ui
}

fn selection_fixture(diff: DiffState, height: f32, viewport: Size) -> TreeTester<SelectionView> {
    TreeTester::with_viewport(
        SelectionView {
            diff,
            height,
            changes: Vec::new(),
        },
        viewport,
    )
}

fn large_unchanged_diff() -> TreeTester<SelectionView> {
    let source: String = (1..=200).map(|n| format!("code({n});\n")).collect();
    let mut diff = DiffState::new(DiffDocument::new(source.as_str(), source.as_str()));
    diff.expand_unchanged = true;
    diff.line_selection = true;
    selection_fixture(diff, 160., Size::new(700., 500.))
}

fn gutter(ui: &TreeTester<SelectionView>, label: &str) -> Point {
    let [left, top, right, bottom] = ui.find(label).unwrap().bounds;
    Point {
        x: f64::from((left + right) / 2.),
        y: f64::from((top + bottom) / 2.),
    }
}

fn settle(ui: &mut TreeTester<SelectionView>) {
    ui.frame();
    assert!(ui.settle_for(60, Duration::from_millis(16)));
}

fn send_pointer(
    ui: &mut TreeTester<SelectionView>,
    phase: PointerPhase,
    position: Point,
    modifiers: Modifiers,
) {
    ui.source.dispatch(
        &mut ui.text,
        pointer_events::event(
            phase,
            position,
            (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            u32::from(phase != PointerPhase::Up),
            modifiers,
        ),
    );
}

fn pointer(ui: &mut TreeTester<SelectionView>, phase: PointerPhase, x: f64, y: f64) {
    send_pointer(ui, phase, Point { x, y }, Modifiers::empty());
    ui.frame();
}

fn click_gutter(ui: &mut TreeTester<SelectionView>, label: &str) {
    let point = gutter(ui, label);
    pointer(ui, PointerPhase::Down, point.x, point.y);
    pointer(ui, PointerPhase::Up, point.x, point.y);
}

fn range(side: DiffSide, start: usize, end: usize) -> Option<DiffLineRange> {
    Some(DiffLineRange { side, start, end })
}

fn shift_down(ui: &mut TreeTester<SelectionView>, label: &str) {
    let position = gutter(ui, label);
    send_pointer(ui, PointerPhase::Down, position, Modifiers::SHIFT);
    ui.frame();
}

fn wheel(
    ui: &mut TreeTester<SelectionView>,
    x: f64,
    delta_x: f64,
    delta_y: f64,
    modifiers: Modifiers,
) {
    ui.source.dispatch(
        &mut ui.text,
        UiEvent::Wheel(WheelEvent {
            position: Point { x, y: 80. },
            delta_x,
            delta_y,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers,
        }),
    );
    settle(ui);
}

#[test]
fn horizontal_wheel_links_split_panes_with_independent_limits() {
    let old = "old ".repeat(75);
    let new = "new ".repeat(30);
    let mut ui = fixture(old, new, DiffLayout::Split);
    let offsets = |ui: &TreeTester<SelectionView>| {
        [DiffSide::Old, DiffSide::New].map(|side| ui.view().diff.horizontal_offset(side))
    };
    wheel(&mut ui, 480., 10_000., 0., Modifiers::empty());
    let [left, right] = offsets(&ui);
    assert!(left > 100. && left == right, "{left} {right}");
    wheel(&mut ui, 160., 10_000., 0., Modifiers::empty());
    let [left, right_after] = offsets(&ui);
    assert!(
        left > right_after && (right - right_after).abs() < 0.1,
        "{left} {right_after}, initial right {right}"
    );
    wheel(&mut ui, 160., 0., -10_000., Modifiers::SHIFT);
    assert_eq!(offsets(&ui), [0., 0.]);
}

#[test]
fn a_diagonal_wheel_preserves_vertical_motion_and_uses_one_unified_pane() {
    let line = "same ".repeat(32);
    let old = format!("old {line}\n{}", "unchanged\n".repeat(24));
    let new = format!("new {line}\n{}", "unchanged\n".repeat(24));
    let mut ui = fixture(old, new, DiffLayout::Unified);
    ui.source.update(|view| view.diff.expand_unchanged = true);
    settle(&mut ui);
    let before = gutter(&ui, "New line 4");
    wheel(&mut ui, 450., 80., 40., Modifiers::empty());
    assert_eq!(ui.view().diff.horizontal_offset(DiffSide::New), 80.);
    assert_eq!(ui.view().diff.horizontal_offset(DiffSide::Old), 80.);
    assert!(gutter(&ui, "New line 4").y < before.y);
}

#[test]
fn dragging_a_native_horizontal_thumb_updates_both_panes() {
    let old = "old ".repeat(75);
    let new = "new ".repeat(45);
    let mut ui = fixture(old, new, DiffLayout::Split);
    pointer(&mut ui, PointerPhase::Move, 65., 195.);
    pointer(&mut ui, PointerPhase::Down, 65., 195.);
    pointer(&mut ui, PointerPhase::Move, 98., 195.);
    pointer(&mut ui, PointerPhase::Up, 98., 195.);
    settle(&mut ui);
    let left = ui.view().diff.horizontal_offset(DiffSide::Old);
    let right = ui.view().diff.horizontal_offset(DiffSide::New);
    assert!(left > 100. && (left - right).abs() < 1., "{left} {right}");
}

#[test]
fn split_gutter_drag_uses_the_pressed_side_and_keeps_the_other_shift_endpoint() {
    let mut ui = fixture(
        "a\nb\nc\nd\ne\nf\n",
        "A\nB\nC\nD\nE\nF\n",
        DiffLayout::Split,
    );
    click_gutter(&mut ui, "New line 3");
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::New, 2, 2));

    shift_down(&mut ui, "New line 5");
    assert!(ui.view().diff.dragging_lines());
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::New, 2, 4));
    let target = gutter(&ui, "Old line 6");
    pointer(&mut ui, PointerPhase::Move, target.x, target.y);
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::New, 2, 5));
    pointer(&mut ui, PointerPhase::Up, target.x, target.y);
    assert!(!ui.view().diff.dragging_lines());

    shift_down(&mut ui, "New line 1");
    let target = gutter(&ui, "New line 4");
    pointer(&mut ui, PointerPhase::Move, target.x, target.y);
    pointer(&mut ui, PointerPhase::Up, target.x, target.y);
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::New, 3, 5));
    click_gutter(&mut ui, "Old line 2");
    click_gutter(&mut ui, "Old line 2");
    assert_eq!(ui.view().changes.last(), Some(&None));
}

#[test]
fn unified_drag_selects_deleted_lines_without_extending_into_added_rows() {
    let mut ui = fixture("a\nb\nc\nd\ne\n", "a\nX\nY\ne\n", DiffLayout::Unified);
    let start = gutter(&ui, "Old line 2");
    let deleted = gutter(&ui, "Old line 4");
    let added = gutter(&ui, "New line 3");
    pointer(&mut ui, PointerPhase::Down, start.x, start.y);
    pointer(&mut ui, PointerPhase::Move, deleted.x, deleted.y);
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::Old, 1, 3));
    pointer(&mut ui, PointerPhase::Move, added.x, added.y);
    pointer(&mut ui, PointerPhase::Up, added.x, added.y);
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::Old, 1, 3));
}

#[test]
fn dragging_past_the_view_keeps_the_press_and_selects_through_virtualized_rows() {
    let old: String = (0..200).map(|i| format!("original {i}\n")).collect();
    let new: String = (0..200).map(|i| format!("changed {i}\n")).collect();
    let mut ui = fixture(old, new, DiffLayout::Split);
    let start = gutter(&ui, "New line 1");
    pointer(&mut ui, PointerPhase::Down, start.x, start.y);
    pointer(&mut ui, PointerPhase::Move, start.x, 270.);
    for _ in 0..30 {
        ui.advance(Duration::from_millis(16));
    }
    assert!(ui.view().diff.dragging_lines());
    let range = ui.view().diff.selected_lines().unwrap();
    assert_eq!((range.side, range.start), (DiffSide::New, 0));
    assert!(range.end >= 20, "{range:?}");
    pointer(&mut ui, PointerPhase::Up, start.x, 270.);
    assert!(!ui.view().diff.dragging_lines());
}

#[test]
fn split_gutter_drag_reverses_anchor_and_then_shift_extends_unchanged_lines() {
    let mut ui = large_unchanged_diff();
    let start = gutter(&ui, "Old line 3");
    let across = gutter(&ui, "New line 6");
    let back = gutter(&ui, "Old line 2");
    pointer(&mut ui, PointerPhase::Down, start.x, start.y);
    assert!(ui.view().diff.dragging_lines());
    pointer(&mut ui, PointerPhase::Move, across.x, across.y);
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::Old, 2, 5));
    pointer(&mut ui, PointerPhase::Move, back.x, back.y);
    pointer(&mut ui, PointerPhase::Up, back.x, back.y);
    assert!(!ui.view().diff.dragging_lines());
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::Old, 1, 2));

    shift_down(&mut ui, "Old line 5");
    let extend = gutter(&ui, "Old line 5");
    send_pointer(&mut ui, PointerPhase::Up, extend, Modifiers::SHIFT);
    ui.frame();
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::Old, 1, 4));
}

#[test]
fn gutter_drag_scrolls_unchanged_lines_past_overscan_and_releases_capture() {
    let mut ui = large_unchanged_diff();
    let from = gutter(&ui, "New line 2");
    pointer(&mut ui, PointerPhase::Down, from.x, from.y);
    pointer(&mut ui, PointerPhase::Move, from.x, 270.);
    ui.advance(Duration::from_millis(500));
    let moved = ui.view().diff.selected_lines().unwrap();
    assert_eq!((moved.side, moved.start), (DiffSide::New, 1));
    assert!(moved.end > 15, "drag stopped at row {}", moved.end);
    assert!(ui.view().diff.dragging_lines());

    pointer(&mut ui, PointerPhase::Up, from.x, 270.);
    let release = ui.view().diff.selected_lines();
    assert!(!ui.view().diff.dragging_lines());
    ui.advance(Duration::from_millis(200));
    assert_eq!(ui.view().diff.selected_lines(), release);
}

#[test]
fn gutter_keeps_both_endpoints_when_events_arrive_in_one_frame() {
    let mut ui = large_unchanged_diff();
    let start = gutter(&ui, "New line 2");
    let end = gutter(&ui, "New line 6");
    send_pointer(&mut ui, PointerPhase::Down, start, Modifiers::empty());
    send_pointer(&mut ui, PointerPhase::Up, end, Modifiers::empty());
    ui.frame();
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::New, 1, 5));
    assert!(!ui.view().diff.dragging_lines());
}
