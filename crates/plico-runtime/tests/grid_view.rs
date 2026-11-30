use plico::{Key, prelude::*};
use plico_renderer::{SemanticRole, UiEvent};
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};
use std::time::Duration;
use std::{collections::HashSet, ops::Range};

struct Photos {
    count: usize,
    cursor: Option<usize>,
    chosen: HashSet<Key>,
    open: Vec<usize>,
    rendered: Range<usize>,
    columns: usize,
    direction: Direction,
    builds: usize,
    drops: Vec<GridReorder>,
}

impl HostView for Photos {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).gap(8.).direction(self.direction).children(|cx| {
            self.builds = 0;
            let response = grid_view(cx, self.count, 90., 58.)
                .height(150.)
                .aria_label("Photos")
                .reorderable(true)
                .multi_select(&mut self.cursor, &mut self.chosen)
                .cells_labeled(
                    |i| i + 100,
                    |i| match i {
                        8 => "Berlin".into(),
                        12 => "Bergen".into(),
                        _ => format!("Photo {i}"),
                    },
                    |cx, i| {
                        self.builds += 1;
                        text!(cx, "Tile {}", i);
                    },
                );
            self.open.extend(response.submitted);
            self.drops.extend(response.reordered);
            self.rendered = response.rendered;
            self.columns = response.columns;
            button(cx).text("Outside");
        });
    }
}

fn photos(count: usize) -> Tester<Photos> {
    let mut ui = Tester::new(
        Photos {
            count,
            cursor: None,
            chosen: HashSet::new(),
            open: Vec::new(),
            rendered: 0..0,
            columns: 0,
            direction: Direction::Ltr,
            builds: 0,
            drops: Vec::new(),
        },
        340,
        250,
    )
    .unwrap();
    ui.settle().unwrap();
    ui
}

fn cell_point(ui: &Tester<Photos>, label: &str, fraction: f32) -> (f64, f64) {
    let [x0, y0, x1, y1] = ui
        .get_by_role(SemanticRole::ListItem, label)
        .unwrap()
        .bounds;
    (
        f64::from(x0 + (x1 - x0) * fraction),
        f64::from((y0 + y1) / 2.),
    )
}

#[test]
fn drag_moves_selected_items_in_order_and_does_not_activate_the_cell() {
    let mut ui = photos(17);
    ui.click("Photo 1").unwrap();
    key(&mut ui, "ArrowDown", Modifiers::SHIFT);
    let (x, y) = cell_point(&ui, "Photo 1", 0.5);
    let (to_x, to_y) = cell_point(&ui, "Photo 5", 0.8);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(to_x, to_y).unwrap();
    let preview = ui.scene_snapshot().unwrap();
    assert_eq!(
        preview
            .commands
            .iter()
            .rev()
            .take_while(|cmd| cmd.starts_with("Fragment"))
            .count(),
        2,
        "the retained cell preview and number badge are separate overlay layers"
    );
    ui.move_pointer(to_x - 1., to_y).unwrap();
    let shifted = ui.scene_snapshot().unwrap();
    assert_ne!(preview.commands.last(), shifted.commands.last());
    assert!(
        ui.placed_nodes()
            .iter()
            .any(|node| node.paint.background.is_some()
                && (node.rect[2] - node.rect[0] - 2.).abs() < 0.1)
    );
    ui.release_at(to_x, to_y).unwrap();
    assert_eq!(
        ui.view().drops,
        [GridReorder {
            items: vec![1, 2, 3, 4],
            before: 6
        }]
    );
    assert_eq!(ui.view().cursor, Some(4));
    assert!(ui.view().open.is_empty());
    assert_eq!(ui.view().chosen.len(), 4);
    assert!(
        !ui.scene_snapshot()
            .unwrap()
            .commands
            .last()
            .is_some_and(|command| command.starts_with("Fragment"))
    );
}

#[test]
fn edge_scroll_keeps_dragging_after_the_source_unmounts_and_escape_cancels() {
    let mut ui = photos(1000);
    let (x, y) = cell_point(&ui, "Photo 0", 0.5);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x, 147.).unwrap();
    for _ in 0..14 {
        ui.advance(Duration::from_millis(32)).unwrap();
    }
    assert!(ui.view().rendered.start > 0);
    assert!(ui.view().builds < 20);
    assert!(
        ui.scene_snapshot()
            .unwrap()
            .commands
            .last()
            .is_some_and(|command| command.starts_with("Fragment"))
    );
    ui.key("Escape").unwrap();
    ui.release_at(x, 147.).unwrap();
    ui.settle().unwrap();
    assert!(ui.view().drops.is_empty());
    assert!(ui.view().open.is_empty());
    assert_eq!(ui.view().cursor, None);
}

#[test]
fn drop_uses_current_scrolled_destination_and_ignores_release_outside_the_grid() {
    let mut ui = photos(1000);
    let (x, y) = cell_point(&ui, "Photo 0", 0.5);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x, 147.).unwrap();
    for _ in 0..14 {
        ui.advance(Duration::from_millis(32)).unwrap();
    }
    assert!(ui.view().rendered.start > 0);
    ui.move_pointer(x, 90.).unwrap();
    ui.release_at(x, 90.).unwrap();
    let drop = &ui.view().drops[0];
    assert_eq!(drop.items, [0]);
    assert!(drop.before > 6 && drop.before < 1000);

    let first = ui.view().rendered.start + 3;
    let (x, y) = cell_point(&ui, &format!("Photo {first}"), 0.5);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x, 105.).unwrap();
    ui.release_at(x, 185.).unwrap();
    assert_eq!(ui.view().drops.len(), 1);
}

fn key(ui: &mut Tester<Photos>, name: &str, modifiers: Modifiers) {
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        name,
        modifiers,
    )))
    .unwrap();
}

#[test]
fn grid_reveals_the_last_row_without_building_a_million_cells() {
    let mut ui = photos(1_000_001);
    assert_eq!(ui.view().columns, 3);
    assert_eq!(ui.view().builds, ui.view().rendered.len());
    assert!(ui.view().builds < 20);
    ui.key("Tab").unwrap();
    let root = ui.get_by_role(SemanticRole::List, "Photos").unwrap();
    assert_eq!(ui.snapshot().focus, Some(root.id));
    ui.key("End").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().cursor, Some(1_000_000));
    assert!(ui.view().builds < 20);
    let last = ui
        .get_by_role(SemanticRole::ListItem, "Photo 1000000")
        .unwrap();
    assert_eq!(last.states.set_position, Some(1_000_001));
    assert_eq!(last.states.set_size, Some(1_000_001));
    let root = ui.get_by_role(SemanticRole::List, "Photos").unwrap();
    assert_eq!(root.active_descendant, Some(last.id));
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().open, [1_000_000]);
    ui.key("Tab").unwrap();
    let outside = ui.get_by_role(SemanticRole::Button, "Outside").unwrap();
    assert_eq!(ui.snapshot().focus, Some(outside.id));
}

#[test]
fn grid_supports_range_selection_typeahead_and_stable_cell_width_after_resize() {
    let mut ui = photos(17);
    ui.click("Photo 1").unwrap();
    key(&mut ui, "ArrowDown", Modifiers::SHIFT);
    assert_eq!(ui.view().cursor, Some(4));
    assert_eq!(
        ui.view().chosen,
        (101_u64..=104).map(Key::Number).collect::<HashSet<_>>()
    );
    ui.key("b").unwrap();
    assert_eq!(ui.view().cursor, Some(8));
    ui.key("b").unwrap();
    assert_eq!(ui.view().cursor, Some(12));
    let command = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    key(&mut ui, "a", command);
    assert_eq!(ui.view().chosen.len(), 17);

    ui.resize(220, 250).unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().columns, 2);
    assert!(ui.view().rendered.contains(&12));
    ui.key("End").unwrap();
    ui.settle().unwrap();
    let prev = ui.get_by_role(SemanticRole::ListItem, "Photo 15").unwrap();
    let last = ui.get_by_role(SemanticRole::ListItem, "Photo 16").unwrap();
    assert!(((prev.bounds[2] - prev.bounds[0]) - (last.bounds[2] - last.bounds[0])).abs() < 1.);
    ui.execute(Command::Click {
        role: "listitem".into(),
        label: "Photo 15".into(),
        occurrence: None,
    })
    .unwrap();
    assert_eq!(ui.view().cursor, Some(15));
    ui.click("Photo 16").unwrap();
    ui.click("Photo 16").unwrap();
    assert_eq!(ui.view().open, [16]);
}

#[test]
fn right_to_left_reflow_mirrors_the_cells_without_changing_their_identity() {
    let mut ui = photos(5);
    let left = ui.get_by_role(SemanticRole::ListItem, "Photo 0").unwrap();
    let right = ui.get_by_role(SemanticRole::ListItem, "Photo 2").unwrap();

    ui.update_view(|view| view.direction = Direction::Rtl)
        .unwrap();
    ui.settle().unwrap();
    let first = ui.get_by_role(SemanticRole::ListItem, "Photo 0").unwrap();
    let third = ui.get_by_role(SemanticRole::ListItem, "Photo 2").unwrap();
    assert_eq!(first.id, left.id);
    assert_eq!(third.id, right.id);
    assert_eq!(first.bounds, right.bounds);
    assert_eq!(third.bounds, left.bounds);

    ui.resize(220, 250).unwrap();
    ui.settle().unwrap();
    let second_row = ui.get_by_role(SemanticRole::ListItem, "Photo 2").unwrap();
    assert_eq!(second_row.id, right.id);
    assert!(second_row.bounds[1] > first.bounds[1]);
    ui.click("Photo 2").unwrap();
    assert_eq!(ui.view().cursor, Some(2));
}

fn touch(ui: &mut Tester<Photos>, id: u32, phase: plico_renderer::PointerPhase, at: (f64, f64)) {
    use plico_renderer::{
        Point, PointerButton, PointerEvent, PointerId, PointerPhase, PointerProperties, PointerType,
    };

    ui.dispatch_event(UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x: at.0, y: at.1 },
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
        modifiers: Modifiers::empty(),
        properties: PointerProperties {
            id: PointerId { lo: id, hi: 1 },
            pointer_type: PointerType::Touch,
            primary: id == 1,
            ..Default::default()
        },
    }))
    .unwrap();
}

fn has_preview(ui: &mut Tester<Photos>) -> bool {
    ui.scene_snapshot()
        .unwrap()
        .commands
        .last()
        .is_some_and(|command| command.starts_with("Fragment"))
}

#[test]
fn a_touch_holds_before_dragging_the_selection_with_the_existing_preview() {
    use plico_renderer::PointerPhase::*;

    let mut ui = photos(17);
    ui.click("Photo 1").unwrap();
    key(&mut ui, "ArrowDown", Modifiers::SHIFT);
    let start = cell_point(&ui, "Photo 1", 0.5);
    let target = cell_point(&ui, "Photo 5", 0.8);
    touch(&mut ui, 1, Down, start);
    assert!(ui.animation_deadline().is_some());
    ui.advance(Duration::from_millis(499)).unwrap();
    touch(&mut ui, 1, Move, (start.0 + 2., start.1));
    assert!(!has_preview(&mut ui));

    touch(&mut ui, 2, Down, target);
    touch(&mut ui, 2, Up, target);
    ui.advance(Duration::from_millis(1)).unwrap();
    assert!(
        !has_preview(&mut ui),
        "a stationary hold only arms the drag"
    );
    touch(&mut ui, 1, Move, target);
    assert!(has_preview(&mut ui));
    touch(&mut ui, 1, Up, target);
    assert_eq!(
        ui.view().drops,
        [GridReorder {
            items: vec![1, 2, 3, 4],
            before: 6
        }]
    );
    assert!(ui.view().open.is_empty());
    assert!(!has_preview(&mut ui));
}

#[test]
fn drifting_under_the_scroll_threshold_starts_the_drag_when_the_hold_elapses() {
    use plico_renderer::PointerPhase::*;

    let mut ui = photos(17);
    let start = cell_point(&ui, "Photo 1", 0.5);
    touch(&mut ui, 1, Down, start);
    touch(&mut ui, 1, Move, (start.0 + 5., start.1));
    ui.advance(Duration::from_millis(499)).unwrap();
    assert!(!has_preview(&mut ui));
    ui.advance(Duration::from_millis(1)).unwrap();
    assert!(has_preview(&mut ui));
    touch(&mut ui, 1, Cancel, start);
    assert!(!has_preview(&mut ui));
    assert!(ui.view().drops.is_empty());
}

#[test]
fn early_touch_motion_scrolls_and_taps_keep_their_activation() {
    use plico_renderer::PointerPhase::*;

    let mut ui = photos(300);
    let start = cell_point(&ui, "Photo 3", 0.5);
    touch(&mut ui, 1, Down, start);
    touch(&mut ui, 1, Move, (start.0, start.1 - 10.));
    ui.advance(Duration::from_millis(550)).unwrap();
    touch(&mut ui, 1, Move, (start.0, start.1 - 65.));
    assert!(
        ui.placed_nodes()
            .iter()
            .any(|node| node.scroll.offset[1] > 0.)
    );
    assert!(!has_preview(&mut ui));
    touch(&mut ui, 1, Up, (start.0, start.1 - 65.));
    assert_eq!(ui.view().cursor, None, "a pan never chooses a cell");
    assert!(ui.view().drops.is_empty());

    let tap = cell_point(&ui, "Photo 6", 0.5);
    for _ in 0..2 {
        touch(&mut ui, 1, Down, tap);
        touch(&mut ui, 1, Up, tap);
        ui.advance(Duration::from_millis(90)).unwrap();
    }
    assert_eq!(ui.view().cursor, Some(6));
    assert_eq!(ui.view().open, [6]);
}

fn grid_offset(ui: &Tester<Photos>) -> f32 {
    ui.placed_nodes()
        .iter()
        .find(|node| node.scroll.range[1] > 0.)
        .unwrap()
        .scroll
        .offset[1]
}

fn release_a_flick(ui: &mut Tester<Photos>) -> f32 {
    use plico_renderer::PointerPhase::*;

    let (x, y) = cell_point(ui, "Photo 3", 0.5);
    touch(ui, 1, Down, (x, y));
    ui.advance(Duration::from_millis(20)).unwrap();
    touch(ui, 1, Move, (x, y - 12.));
    ui.advance(Duration::from_millis(20)).unwrap();
    touch(ui, 1, Move, (x, y - 34.));
    ui.advance(Duration::from_millis(20)).unwrap();
    touch(ui, 1, Up, (x, y - 55.));
    grid_offset(ui)
}

#[test]
fn touch_momentum_is_frame_rate_independent_and_reaches_virtualized_rows() {
    let mut fine = photos(300);
    let mut coarse = photos(300);
    let released = release_a_flick(&mut fine);
    assert_eq!(released, release_a_flick(&mut coarse));
    assert!(fine.has_animation());
    let start = fine.view().rendered.start;
    for _ in 0..200 {
        fine.advance(Duration::from_millis(10)).unwrap();
    }
    coarse.advance(Duration::from_secs(2)).unwrap();
    let fine_offset = grid_offset(&fine);
    assert!(fine_offset > released + 200.);
    assert!((fine_offset - grid_offset(&coarse)).abs() < 0.1);
    assert!(fine.view().rendered.start > start);
    assert!(fine.view().cursor.is_none());
    assert!(fine.view().drops.is_empty());
}

#[test]
fn a_touch_catches_momentum_without_selecting_and_can_pan_again() {
    use plico_renderer::PointerPhase::*;

    let mut ui = photos(300);
    let released = release_a_flick(&mut ui);
    ui.advance(Duration::from_millis(40)).unwrap();
    let caught = grid_offset(&ui);
    assert!(caught > released);
    let target = cell_point(&ui, "Photo 6", 0.5);
    touch(&mut ui, 1, Down, target);
    ui.advance(Duration::from_millis(550)).unwrap();
    assert_eq!(grid_offset(&ui), caught);
    touch(&mut ui, 1, Up, target);
    assert!(ui.view().cursor.is_none());
    touch(&mut ui, 1, Down, target);
    touch(&mut ui, 1, Up, target);
    assert_eq!(ui.view().cursor, Some(6));

    let mut ui = photos(300);
    release_a_flick(&mut ui);
    ui.advance(Duration::from_millis(40)).unwrap();
    let caught = grid_offset(&ui);
    let (x, y) = cell_point(&ui, "Photo 6", 0.5);
    touch(&mut ui, 1, Down, (x, y));
    touch(&mut ui, 1, Move, (x, y - 12.));
    touch(&mut ui, 1, Move, (x, y - 34.));
    touch(&mut ui, 1, Cancel, (x, y - 34.));
    assert!(grid_offset(&ui) > caught);
    assert!(ui.view().cursor.is_none());
    assert!(ui.view().drops.is_empty());
}

#[test]
fn reduced_motion_keeps_direct_pan_but_disables_momentum() {
    let mut ui = photos(300);
    ui.dispatch_event(UiEvent::WindowMetrics(plico_renderer::WindowMetrics {
        reduced_motion: true,
        ..Default::default()
    }))
    .unwrap();
    let released = release_a_flick(&mut ui);
    assert!(released > 0.);
    ui.advance(Duration::from_millis(250)).unwrap();
    assert_eq!(grid_offset(&ui), released);
}

#[test]
fn momentum_clamps_at_the_scroll_boundary_and_stops_on_window_blur() {
    let mut short = photos(17);
    release_a_flick(&mut short);
    short.advance(Duration::from_secs(1)).unwrap();
    let node = short
        .placed_nodes()
        .iter()
        .find(|node| node.scroll.range[1] > 0.)
        .unwrap();
    assert_eq!(node.scroll.offset[1], node.scroll.range[1]);
    short.settle().unwrap();
    assert!(!short.has_animation());

    let mut long = photos(300);
    release_a_flick(&mut long);
    long.advance(Duration::from_millis(40)).unwrap();
    let before_blur = grid_offset(&long);
    long.dispatch_event(UiEvent::Focus(false)).unwrap();
    long.advance(Duration::from_secs(1)).unwrap();
    assert_eq!(grid_offset(&long), before_blur);
}

#[test]
fn touch_cancel_and_focus_loss_clear_pending_holds_and_active_drags() {
    use plico_renderer::PointerPhase::*;

    let mut ui = photos(40);
    let start = cell_point(&ui, "Photo 0", 0.5);
    let target = cell_point(&ui, "Photo 4", 0.8);
    touch(&mut ui, 1, Down, start);
    touch(&mut ui, 1, Cancel, start);
    ui.advance(Duration::from_millis(700)).unwrap();
    touch(&mut ui, 1, Move, target);
    touch(&mut ui, 1, Up, target);
    assert!(!has_preview(&mut ui));
    assert_eq!(ui.view().cursor, None);

    touch(&mut ui, 1, Down, start);
    ui.advance(Duration::from_millis(500)).unwrap();
    touch(&mut ui, 1, Move, target);
    assert!(has_preview(&mut ui));
    ui.dispatch_event(UiEvent::Focus(false)).unwrap();
    touch(&mut ui, 1, Up, target);
    assert!(!has_preview(&mut ui));
    assert!(ui.view().drops.is_empty());
    assert!(ui.view().open.is_empty());
}
