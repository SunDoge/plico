use std::time::Duration;

use plico::prelude::*;
use plico_editor::{DiffDocument, DiffLayout, DiffLineRange, DiffSide, DiffState, diff_view};
use plico_renderer::{
    GesturePhase, Point, PointerButton, PointerEvent, PointerPhase, UiEvent, WheelDeltaMode,
    WheelEvent,
};
use plico_runtime::{HostView, testing::Tester};

struct SelectionView {
    diff: DiffState,
    changes: Vec<Option<DiffLineRange>>,
}

impl HostView for SelectionView {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let response = diff_view(cx, &mut self.diff, 200.);
        if response.selection_changed {
            self.changes.push(self.diff.selected_lines());
        }
    }
}

fn fixture(
    old: impl Into<String>,
    new: impl Into<String>,
    layout: DiffLayout,
) -> Tester<SelectionView> {
    let mut diff = DiffState::new(DiffDocument::new(old.into(), new.into()));
    diff.layout = layout;
    diff.line_selection = true;
    let mut ui = Tester::new(
        SelectionView {
            diff,
            changes: Vec::new(),
        },
        640,
        320,
    )
    .unwrap();
    ui.settle().unwrap();
    ui
}

fn gutter(ui: &Tester<SelectionView>, label: &str) -> Point {
    let [left, top, right, bottom] = ui.find(label).unwrap().bounds;
    Point {
        x: f64::from((left + right) / 2.),
        y: f64::from((top + bottom) / 2.),
    }
}

fn range(side: DiffSide, start: usize, end: usize) -> Option<DiffLineRange> {
    Some(DiffLineRange { side, start, end })
}

fn shift_down(ui: &mut Tester<SelectionView>, label: &str) {
    let position = gutter(ui, label);
    ui.dispatch_event(UiEvent::Pointer(PointerEvent {
        phase: PointerPhase::Down,
        position,
        button: Some(PointerButton::Primary),
        buttons: 1,
        modifiers: Modifiers::SHIFT,
        properties: Default::default(),
    }))
    .unwrap();
}

fn wheel(ui: &mut Tester<SelectionView>, x: f64, delta_x: f64, delta_y: f64, modifiers: Modifiers) {
    ui.dispatch_event(UiEvent::Wheel(WheelEvent {
        position: Point { x, y: 80. },
        delta_x,
        delta_y,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers,
    }))
    .unwrap();
    ui.settle().unwrap();
}

#[test]
fn horizontal_wheel_links_split_panes_with_independent_limits() {
    let old = "old ".repeat(75);
    let new = "new ".repeat(30);
    let mut ui = fixture(old, new, DiffLayout::Split);
    let offsets = |ui: &Tester<SelectionView>| {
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
    ui.update_view(|view| view.diff.expand_unchanged = true)
        .unwrap();
    ui.settle().unwrap();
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
    ui.move_pointer(65., 195.).unwrap();
    ui.press_at(65., 195.).unwrap();
    ui.move_pointer(98., 195.).unwrap();
    ui.release_at(98., 195.).unwrap();
    ui.settle().unwrap();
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
    ui.click("New line 3").unwrap();
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::New, 2, 2));

    shift_down(&mut ui, "New line 5");
    assert!(ui.view().diff.dragging_lines());
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::New, 2, 4));
    let target = gutter(&ui, "Old line 6");
    ui.move_pointer(target.x, target.y).unwrap();
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::New, 2, 5));
    ui.release_at(target.x, target.y).unwrap();
    assert!(!ui.view().diff.dragging_lines());

    shift_down(&mut ui, "New line 1");
    let target = gutter(&ui, "New line 4");
    ui.move_pointer(target.x, target.y).unwrap();
    ui.release_at(target.x, target.y).unwrap();
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::New, 3, 5));
    ui.click("Old line 2").unwrap();
    ui.click("Old line 2").unwrap();
    assert_eq!(ui.view().changes.last(), Some(&None));
}

#[test]
fn unified_drag_selects_deleted_lines_without_extending_into_added_rows() {
    let mut ui = fixture("a\nb\nc\nd\ne\n", "a\nX\nY\ne\n", DiffLayout::Unified);
    let start = gutter(&ui, "Old line 2");
    let deleted = gutter(&ui, "Old line 4");
    let added = gutter(&ui, "New line 3");
    ui.press_at(start.x, start.y).unwrap();
    ui.move_pointer(deleted.x, deleted.y).unwrap();
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::Old, 1, 3));
    ui.move_pointer(added.x, added.y).unwrap();
    ui.release_at(added.x, added.y).unwrap();
    assert_eq!(ui.view().diff.selected_lines(), range(DiffSide::Old, 1, 3));
}

#[test]
fn dragging_past_the_view_keeps_the_press_and_selects_through_virtualized_rows() {
    let old: String = (0..200).map(|i| format!("original {i}\n")).collect();
    let new: String = (0..200).map(|i| format!("changed {i}\n")).collect();
    let mut ui = fixture(old, new, DiffLayout::Split);
    let start = gutter(&ui, "New line 1");
    ui.press_at(start.x, start.y).unwrap();
    ui.move_pointer(start.x, 270.).unwrap();
    for _ in 0..30 {
        ui.advance(Duration::from_millis(16)).unwrap();
    }
    assert!(ui.view().diff.dragging_lines());
    let range = ui.view().diff.selected_lines().unwrap();
    assert_eq!((range.side, range.start), (DiffSide::New, 0));
    assert!(range.end >= 20, "{range:?}");
    ui.release_at(start.x, 270.).unwrap();
    assert!(!ui.view().diff.dragging_lines());
}
