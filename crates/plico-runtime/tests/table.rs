use plico::{Key, prelude::*};
use plico_renderer::{
    GesturePhase, Point, PointerButton, PointerEvent, PointerPhase, SemanticRole,
    SemanticSortDirection, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_runtime::{HostView, testing::Tester};

const COLUMNS: [TableColumnSpec<'static>; 4] = [
    TableColumnSpec {
        sortable: true,
        min_width: 85.,
        ..TableColumnSpec::new("name", "Name")
    },
    TableColumnSpec {
        sortable: true,
        width: 100.,
        min_width: 65.,
        max_width: 130.,
        align: Justify::End,
        ..TableColumnSpec::new("size", "Size")
    },
    TableColumnSpec {
        width: 100.,
        ..TableColumnSpec::new("kind", "Kind")
    },
    TableColumnSpec {
        fixed: true,
        width: 80.,
        ..TableColumnSpec::new("owner", "Owner")
    },
];

#[derive(Default)]
struct Files {
    state: TableState,
    count: usize,
    built: usize,
    fixed_rows: bool,
    direction: Direction,
    frozen: bool,
    cells: bool,
    keep_context_selection: bool,
    context_cells: Vec<(usize, usize)>,
    covered_clicks: usize,
    changes: usize,
    opened: Vec<Key>,
}

impl HostView for Files {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.built = 0;
        let mut columns = COLUMNS;
        if self.frozen {
            columns[0].width = 85.;
            columns[0].frozen = true;
            columns[1].frozen = true;
            columns[3].frozen = true;
        }
        if self.cells {
            columns[0].row_header = true;
            columns[0].width = 85.;
        }
        let mut table = table(cx)
            .cell_select(self.cells)
            .menu_keeps_selection(self.keep_context_selection)
            .height(200.)
            .direction(self.direction)
            .aria_label("Files");
        if self.fixed_rows {
            table = table.row_height(32.);
        }
        let response = table.rows(
            &mut self.state, &columns, self.count,
            |i| (i as u64).into(),
            |i| format!("File {i}"),
            |cx, row, col| {
                if self.cells && cx.secondary_clicked() {
                    self.context_cells.push((row, col));
                }
                if col == 0 {
                    self.built += 1;
                    if row == 0 {
                        text(cx, "A longer file description that wraps across a few lines in the table and increases this row's height.");
                    } else {
                        text!(cx, "Filename {}", row).ellipsis(true);
                    }
                } else if self.frozen && col == 2 {
                    if button(cx).text("Action").width_percent(100.).clicked() {
                        self.covered_clicks += 1;
                    }
                } else if row == 0 && col == 2 {
                    text(cx, "File with signed data (archive)").ellipsis(true);
                } else {
                    text(cx, "Value");
                }
            },
        );
        self.changes += usize::from(response.changed);
        self.opened.extend(response.submitted);
    }
}

fn files(count: usize) -> Tester<Files> {
    let mut ui = Tester::new(
        Files {
            count,
            ..Default::default()
        },
        500,
        250,
    )
    .unwrap();
    ui.settle().unwrap();
    ui
}

fn header(ui: &Tester<Files>, name: &str) -> plico_renderer::SemanticNode {
    ui.get_by_role(SemanticRole::ColumnHeader, name).unwrap()
}

fn center(bounds: [f32; 4]) -> (f64, f64) {
    (
        f64::from((bounds[0] + bounds[2]) * 0.5),
        f64::from((bounds[1] + bounds[3]) * 0.5),
    )
}

fn click_modified(ui: &mut Tester<Files>, name: &str, modifiers: Modifiers) {
    let (x, y) = center(header(ui, name).bounds);
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        ui.dispatch_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x, y },
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers,
            properties: Default::default(),
        }))
        .unwrap();
    }
}

#[test]
fn sorting_preserves_header_focus_and_reports_the_accessible_direction() {
    let mut ui = files(20);
    ui.click("Name").unwrap();
    assert_eq!(
        ui.view().state.sort,
        [TableSort {
            column: "name",
            descending: false
        }]
    );
    assert_eq!(
        header(&ui, "Name").states.sort_direction,
        Some(SemanticSortDirection::Ascending)
    );
    click_modified(&mut ui, "Size", Modifiers::SHIFT);
    assert_eq!(ui.view().state.sort.len(), 2);
    assert_eq!(ui.view().state.sort[1].column, "size");
    click_modified(&mut ui, "Size", Modifiers::SHIFT);
    assert!(ui.view().state.sort[1].descending);
    click_modified(&mut ui, "Size", Modifiers::SHIFT);
    assert_eq!(ui.view().state.sort.len(), 1);
    assert!(header(&ui, "Size").states.sortable_column);
    let table = ui.get_by_role(SemanticRole::Table, "Files").unwrap();
    assert_eq!(ui.snapshot().focus, Some(table.id));
    ui.key("Tab").unwrap();
    let name = header(&ui, "Name");
    assert_eq!(ui.snapshot().focus, Some(name.id));
    assert!(ui.placed_nodes().iter().any(|node| node.rect == name.bounds
        && node.paint.outline_width == 2.
        && node.paint.outline_offset == -2.));
    ui.key("Enter").unwrap();
    assert!(ui.view().state.sort[0].descending);
    assert_eq!(
        header(&ui, "Name").states.sort_direction,
        Some(SemanticSortDirection::Descending)
    );
    assert_eq!(ui.view().changes, 5);
}

#[test]
fn resizing_keeps_previous_flexible_columns_and_commits_once() {
    let mut ui = files(25);
    let name = header(&ui, "Name").bounds;
    let size = header(&ui, "Size").bounds;
    let x = f64::from(size[2] - 3.);
    let y = center(size).1;
    ui.move_pointer(x, y).unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::EwResize);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 15., y).unwrap();
    assert_eq!(ui.view().changes, 0);
    ui.move_pointer(x + 90., y).unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::EwResize);
    ui.release_at(x + 90., y).unwrap();
    assert_ne!(ui.pointer_cursor(), CursorStyle::EwResize);
    assert_eq!(ui.view().changes, 1);
    assert_eq!(ui.view().state.columns.widths.get("size"), Some(&130.));
    assert_eq!(header(&ui, "Name").bounds, name);
    let after = header(&ui, "Size").bounds;
    assert!((after[2] - after[0] - 130.).abs() < 1.);
    assert!(ui.view().state.sort.is_empty());
}

#[test]
fn double_click_fits_using_visible_cell_content_and_changes_once() {
    let mut ui = files(25);
    let kind = header(&ui, "Kind").bounds;
    let x = f64::from(kind[2] - 3.);
    let y = center(kind).1;
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    assert_eq!(ui.view().changes, 0);
    ui.press_at(x, y).unwrap();
    ui.release_at(x, y).unwrap();
    ui.settle().unwrap();
    assert!(ui.view().state.columns.widths.get("kind").copied().unwrap() > 150.);
    assert_eq!(ui.view().changes, 1);
}

#[test]
fn moving_reorders_columns_but_escape_restores_the_starting_order() {
    let mut ui = files(25);
    let (x, y) = center(header(&ui, "Name").bounds);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 142., y).unwrap();
    assert_eq!(
        ui.view().state.columns.order,
        ["size", "name", "kind", "owner"]
    );
    ui.key("Escape").unwrap();
    ui.release_at(x + 142., y).unwrap();
    assert!(ui.view().state.columns.order.is_empty());
    assert_eq!(ui.view().changes, 0);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 142., y).unwrap();
    ui.release_at(x + 142., y).unwrap();
    assert_eq!(
        ui.view().state.columns.order,
        ["size", "name", "kind", "owner"]
    );
    assert_eq!(ui.view().changes, 1);
}

#[test]
fn variable_rows_wrap_and_navigation_keeps_only_a_viewport_of_cells_mounted() {
    let mut ui = files(100_002);
    let first = ui.get_by_role(SemanticRole::Row, "File 0").unwrap();
    let second = ui.get_by_role(SemanticRole::Row, "File 1").unwrap();
    assert!(first.bounds[3] - first.bounds[1] > second.bounds[3] - second.bounds[1]);
    assert!(ui.view().built < 16);
    ui.key("Tab").unwrap();
    ui.key("End").unwrap();
    ui.settle().unwrap();
    let last = ui.get_by_role(SemanticRole::Row, "File 100001").unwrap();
    assert_eq!(last.states.set_position, Some(100_002));
    assert_eq!(last.states.set_size, Some(100_002));
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().opened, [Key::Number(100_001)]);
    assert!(ui.view().built < 16);
}

#[test]
fn horizontal_scrolling_moves_headers_and_body_together() {
    let mut ui = Tester::new(
        Files {
            count: 100,
            fixed_rows: true,
            ..Default::default()
        },
        210,
        250,
    )
    .unwrap();
    ui.settle().unwrap();
    let before = header(&ui, "Size").bounds;
    let body = ui.get_by_role(SemanticRole::Row, "File 0").unwrap();
    let wheel = |x, y| {
        UiEvent::Wheel(WheelEvent {
            position: Point { x: 80., y: 95. },
            delta_x: x,
            delta_y: y,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::default(),
        })
    };
    ui.dispatch_event(wheel(50., 0.)).unwrap();
    let after = header(&ui, "Size").bounds;
    assert_eq!(after[0], before[0] - 50.);
    assert_eq!(
        ui.get_by_role(SemanticRole::Row, "File 0").unwrap().bounds[0],
        body.bounds[0] - 50.
    );
    let before_vertical = ui.get_by_role(SemanticRole::Row, "File 4").unwrap().bounds[1];
    ui.dispatch_event(wheel(12., 80.)).unwrap();
    assert_eq!(header(&ui, "Size").bounds[0], after[0] - 12.);
    let row = ui.get_by_role(SemanticRole::Row, "File 4").unwrap();
    assert!(row.bounds[1] < before_vertical);

    // Drag the horizontal overlay thumb after scrolling both nested ports.
    let before_drag = header(&ui, "Size").bounds[0];
    ui.press_at(80., 196.).unwrap();
    ui.move_pointer(112., 196.).unwrap();
    ui.release_at(112., 196.).unwrap();
    let after_drag = header(&ui, "Size").bounds[0];
    assert!(after_drag < before_drag);

    // A discrete Shift+wheel notch uses horizontal interpolation.
    let UiEvent::Wheel(mut notch) = wheel(0., -30.) else {
        unreachable!()
    };
    notch.delta_mode = WheelDeltaMode::Line;
    notch.modifiers = Modifiers::SHIFT;
    ui.dispatch_event(UiEvent::Wheel(notch)).unwrap();
    ui.settle().unwrap();
    assert_eq!(header(&ui, "Size").bounds[0], after_drag + 30.);
}

#[test]
fn frozen_columns_stay_at_the_leading_edge_and_receive_hits_over_scrolling_columns() {
    for (direction, sign) in [(Direction::Ltr, 1.), (Direction::Rtl, -1.)] {
        let mut ui = Tester::new(
            Files {
                count: 25,
                fixed_rows: true,
                direction,
                frozen: true,
                ..Default::default()
            },
            240,
            250,
        )
        .unwrap();
        ui.settle().unwrap();
        let name = header(&ui, "Name").bounds;
        let size = header(&ui, "Size").bounds;
        let kind = header(&ui, "Kind").bounds;
        let owner = header(&ui, "Owner").bounds;
        match direction {
            Direction::Ltr => {
                assert_eq!([name[0], name[2], size[0], size[2]], [0., 85., 85., 185.])
            }
            Direction::Rtl => assert_eq!(
                [name[0], name[2], size[0], size[2]],
                [155., 240., 55., 155.]
            ),
        }
        let first_row_title = ui
            .get_by_role(SemanticRole::Label, "Filename 1")
            .unwrap()
            .bounds;
        ui.dispatch_event(UiEvent::Wheel(WheelEvent {
            position: Point { x: 120., y: 100. },
            delta_x: sign * 80.,
            delta_y: 0.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }))
        .unwrap();
        assert_eq!(header(&ui, "Name").bounds, name);
        assert_eq!(header(&ui, "Size").bounds, size);
        assert_eq!(header(&ui, "Kind").bounds[0], kind[0] - sign as f32 * 80.);
        assert_eq!(header(&ui, "Owner").bounds[0], owner[0] - sign as f32 * 80.);
        assert_eq!(
            ui.get_by_role(SemanticRole::Label, "Filename 1")
                .unwrap()
                .bounds,
            first_row_title
        );
        click_modified(&mut ui, "Size", Modifiers::empty());
        assert_eq!(ui.view().state.sort[0].column, "size");
        assert_eq!(header(&ui, "Name").bounds, name);
        let x = if direction == Direction::Rtl {
            103.
        } else {
            123.
        };
        ui.press_at(x, 80.).unwrap();
        ui.release_at(x, 80.).unwrap();
        assert_eq!(ui.view().covered_clicks, 0);
        assert_eq!(ui.view().state.selected, Some(Key::Number(1)));

        let before_resize = header(&ui, "Kind").bounds[0];
        ui.resize(270, 250).unwrap();
        ui.settle().unwrap();
        let edge_shift = if direction == Direction::Rtl { 30. } else { 0. };
        assert_eq!(header(&ui, "Kind").bounds[0], before_resize + edge_shift);
        assert_eq!(header(&ui, "Name").bounds[0], name[0] + edge_shift);

        ui.update_view(|view| view.state.columns.order = vec!["kind", "name", "size"])
            .unwrap();
        assert!(
            !ui.placed_nodes()
                .iter()
                .any(|node| node.paint.sticky_insets.inline_start().is_some())
        );
    }
}

struct WideTable {
    state: TableState,
    columns: Vec<TableColumnSpec<'static>>,
    built: usize,
    direction: Direction,
    cells: bool,
}

impl WideTable {
    fn new(direction: Direction, flexible: bool) -> Self {
        static NAMES: std::sync::LazyLock<[String; 200]> =
            std::sync::LazyLock::new(|| std::array::from_fn(|i| format!("Column {i}")));
        let columns = NAMES
            .iter()
            .enumerate()
            .map(|(index, label)| TableColumnSpec {
                width: if flexible && index == 0 { 0. } else { 60. },
                frozen: index == 0,
                ..TableColumnSpec::new(label, label)
            })
            .collect();
        Self {
            state: Default::default(),
            columns,
            built: 0,
            direction,
            cells: false,
        }
    }
}

impl HostView for WideTable {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.built = 0;
        table(cx)
            .aria_label("Wide table")
            .direction(self.direction)
            .height(160.)
            .row_height(32.)
            .virtual_columns(true)
            .cell_select(self.cells)
            .rows(
                &mut self.state,
                &self.columns,
                200,
                |row| (row as u64).into(),
                |row| format!("Row {row}"),
                |cx, row, column| {
                    self.built += 1;
                    if column == 1 && row == 0 {
                        button(cx).text("Keep focus");
                    } else if column == 4 && row == 0 {
                        button(cx)
                            .text("Reveal focus")
                            .width_percent(100.)
                            .min_width(0.);
                    } else {
                        text!(cx, "{row}:{column}");
                    }
                },
            );
    }
}

#[test]
fn wide_tables_mount_only_window_frozen_and_focused_cells_with_stable_positions() {
    for (direction, delta) in [(Direction::Ltr, 1.), (Direction::Rtl, -1.)] {
        let mut ui = Tester::new(WideTable::new(direction, false), 240, 180).unwrap();
        ui.settle().unwrap();
        let table = ui.get_by_role(SemanticRole::Table, "Wide table").unwrap();
        assert_eq!(table.states.column_count, Some(200));
        assert_eq!(ui.all_by_role(SemanticRole::ColumnHeader).len(), 200);
        assert!(ui.view().built < 70, "built {} body cells", ui.view().built);
        let kept = ui.get_by_role(SemanticRole::Button, "Keep focus").unwrap();
        let (x, y) = center(kept.bounds);
        ui.press_at(x, y).unwrap();
        ui.release_at(x, y).unwrap();
        assert_eq!(ui.snapshot().focus, Some(kept.id));

        ui.dispatch_event(UiEvent::Wheel(WheelEvent {
            position: Point { x: 100., y: 72. },
            delta_x: delta * 4_800.,
            delta_y: 0.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }))
        .unwrap();
        let headers = ui.all_by_role(SemanticRole::ColumnHeader);
        assert_eq!(headers.len(), 200);
        let header = headers
            .iter()
            .find(|n| n.states.column_index == Some(81))
            .unwrap();
        let cells = ui.all_by_role(SemanticRole::Cell);
        assert!(
            cells
                .iter()
                .all(|cell| matches!(cell.states.column_index, Some(0 | 1 | 78..=85)))
        );
        let visible = cells
            .iter()
            .find(|c| c.states.column_index == Some(81))
            .unwrap();
        assert_eq!(
            [visible.bounds[0], visible.bounds[2]],
            [header.bounds[0], header.bounds[2]]
        );
        assert!(cells.iter().any(|cell| cell.states.column_index == Some(0)));
        assert_eq!(
            ui.get_by_role(SemanticRole::Button, "Keep focus")
                .unwrap()
                .id,
            kept.id
        );
        assert_eq!(ui.snapshot().focus, Some(kept.id));
        assert!(ui.view().built < 85);

        ui.dispatch_event(UiEvent::Wheel(WheelEvent {
            position: Point { x: 100., y: 72. },
            delta_x: delta * 1_200.,
            delta_y: 0.,
            delta_mode: WheelDeltaMode::Line,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }))
        .unwrap();
        ui.settle().unwrap();
        assert!(
            ui.all_by_role(SemanticRole::Cell)
                .iter()
                .any(|c| c.states.column_index == Some(101))
        );
        assert_eq!(ui.snapshot().focus, Some(kept.id));
        assert!(ui.view().built < 85);
    }
}

#[test]
fn flexible_columns_disable_horizontal_virtualization_until_all_widths_are_known() {
    let mut ui = Tester::new(WideTable::new(Direction::Ltr, true), 240, 180).unwrap();
    ui.settle().unwrap();
    assert!(ui.view().built >= 800);
    ui.update_view(|table| {
        table.state.columns.widths.insert("Column 0", 60.);
    })
    .unwrap();
    ui.settle().unwrap();
    assert!(ui.view().built < 70);
    assert_eq!(ui.all_by_role(SemanticRole::ColumnHeader).len(), 200);
}

#[test]
fn keyboard_focus_reveals_a_mounted_overscan_cell() {
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut ui = Tester::new(WideTable::new(direction, false), 240, 180).unwrap();
        ui.settle().unwrap();
        let before = ui
            .get_by_role(SemanticRole::Button, "Reveal focus")
            .unwrap();
        assert!(before.bounds[0] >= 240. || before.bounds[2] <= 0.);
        let kept = ui.get_by_role(SemanticRole::Button, "Keep focus").unwrap();
        let (x, y) = center(kept.bounds);
        ui.press_at(x, y).unwrap();
        ui.release_at(x, y).unwrap();
        ui.key("Tab").unwrap();
        ui.settle().unwrap();
        let after = ui
            .get_by_role(SemanticRole::Button, "Reveal focus")
            .unwrap();
        assert_eq!(ui.snapshot().focus, Some(after.id));
        assert!(after.bounds[0] >= 0. && after.bounds[2] <= 240.);
        assert_eq!(after.id, before.id);
    }
}

fn cell_table(direction: Direction) -> Tester<Files> {
    let mut view = Files {
        count: 20,
        fixed_rows: true,
        direction,
        cells: true,
        ..Default::default()
    };
    view.state.selection = Some(Default::default());
    let mut ui = Tester::new(view, 500, 250).unwrap();
    ui.settle().unwrap();
    ui
}

fn point_at_cell(ui: &Tester<Files>, row: usize, header_name: &str) -> (f64, f64) {
    let row = ui
        .get_by_role(SemanticRole::Row, &format!("File {row}"))
        .unwrap();
    (
        center(header(ui, header_name).bounds).0,
        center(row.bounds).1,
    )
}

fn select_cell(ui: &mut Tester<Files>, row: usize, title: &str, modifiers: Modifiers) {
    let (x, y) = point_at_cell(ui, row, title);
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        ui.dispatch_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x, y },
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers,
            properties: Default::default(),
        }))
        .unwrap();
    }
}

fn assert_rows(ui: &Tester<Files>, rows: &[u64]) {
    assert_eq!(
        *ui.view().state.selection.as_ref().unwrap(),
        rows.iter()
            .copied()
            .map(Key::Number)
            .collect::<std::collections::HashSet<_>>()
    );
}

fn extend_key(ui: &mut Tester<Files>, name: &str, modifiers: Modifiers) {
    ui.dispatch_event(UiEvent::Key(plico_renderer::KeyEvent {
        phase: plico_renderer::KeyPhase::Down,
        key: name.into(),
        code: name.into(),
        key_without_modifiers: name.into(),
        text: None,
        text_with_all_modifiers: None,
        location: plico_renderer::KeyLocation::Standard,
        modifiers,
        repeat: false,
        synthetic: false,
    }))
    .unwrap();
}

#[test]
fn cell_selection_click_shift_drag_and_row_headers() {
    let mut ui = cell_table(Direction::Ltr);
    let (x, y) = point_at_cell(&ui, 0, "Size");
    ui.press_at(x, y).unwrap();
    assert_rows(&ui, &[0]);
    assert_eq!(ui.view().state.selected_columns(&COLUMNS), ["size"]);
    ui.release_at(x, y).unwrap();

    select_cell(&mut ui, 2, "Kind", Modifiers::SHIFT);
    assert_rows(&ui, &[0, 1, 2]);
    assert_eq!(ui.view().state.selected_columns(&COLUMNS), ["size", "kind"]);
    let (x, y) = point_at_cell(&ui, 1, "Size");
    ui.press_at(x, y).unwrap();
    assert_rows(&ui, &[0, 1, 2]);
    let (to_x, to_y) = point_at_cell(&ui, 3, "Owner");
    ui.move_pointer(to_x, to_y).unwrap();
    assert_rows(&ui, &[1, 2, 3]);
    assert_eq!(
        ui.view().state.selected_columns(&COLUMNS),
        ["size", "kind", "owner"]
    );
    ui.release_at(to_x, to_y).unwrap();

    select_cell(&mut ui, 1, "Name", Modifiers::empty());
    assert_rows(&ui, &[1]);
    assert!(ui.view().state.cells.all);
    assert!(
        ui.all_by_role(SemanticRole::RowHeader)
            .iter()
            .any(|cell| cell.states.selected == Some(true))
    );

    click_modified(&mut ui, "Name", Modifiers::empty());
    assert_eq!(ui.view().state.selection.as_ref().unwrap().len(), 20);
    assert!(ui.view().state.sort.is_empty());
}

#[test]
fn cell_keyboard_matches_screen_direction_and_collapses_to_one_cell() {
    for (direction, forward) in [
        (Direction::Ltr, "ArrowRight"),
        (Direction::Rtl, "ArrowLeft"),
    ] {
        let mut ui = cell_table(direction);
        select_cell(&mut ui, 1, "Size", Modifiers::empty());
        extend_key(&mut ui, forward, Modifiers::SHIFT);
        assert_eq!(ui.view().state.selected_columns(&COLUMNS), ["size", "kind"]);
        extend_key(&mut ui, "ArrowDown", Modifiers::SHIFT);
        assert_rows(&ui, &[1, 2]);
        assert_eq!(ui.view().state.selected_columns(&COLUMNS), ["size", "kind"]);
        extend_key(&mut ui, "ArrowUp", Modifiers::empty());
        assert_rows(&ui, &[1]);
        assert_eq!(ui.view().state.selected_columns(&COLUMNS), ["kind"]);
        let primary = if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        };
        extend_key(&mut ui, "a", primary);
        assert_eq!(ui.view().state.selection.as_ref().unwrap().len(), 20);
        assert!(ui.view().state.cells.all);
    }
}

#[test]
fn cell_drag_autoscrolls_both_axes_and_extends_over_new_virtual_cells() {
    let mut table = WideTable::new(Direction::Ltr, false);
    table.cells = true;
    table.state.selection = Some(Default::default());
    let mut ui = Tester::new(table, 240, 180).unwrap();
    ui.settle().unwrap();
    ui.press_at(150., 48.).unwrap();
    ui.move_pointer(257., 177.).unwrap();
    for _ in 0..32 {
        ui.advance(std::time::Duration::from_millis(16)).unwrap();
    }
    let selected = ui.view().state.selection.as_ref().unwrap();
    assert!(
        selected.len() > 8,
        "selected {:?}, cells {:?}, ports {:?}",
        selected,
        ui.view().state.cells,
        ui.placed_nodes()
            .iter()
            .filter(|node| node.scroll.scrollable.contains(&true))
            .map(|node| node.scroll)
            .collect::<Vec<_>>()
    );
    assert!(selected.contains(&Key::Number(0)));
    assert!(
        ui.view()
            .state
            .cells
            .cursor
            .unwrap()
            .strip_prefix("Column ")
            .unwrap()
            .parse::<usize>()
            .unwrap()
            > 8
    );
    let ids = ui.all_by_role(SemanticRole::Cell);
    assert!(
        ids.iter().any(|cell| cell.states.column_index == Some(2)),
        "origin column stays mounted"
    );
    let offset = |ui: &Tester<WideTable>| {
        ui.placed_nodes()
            .iter()
            .find(|port| port.scroll.scrollable[0])
            .unwrap()
            .scroll
            .offset[0]
    };
    let before = offset(&ui);
    assert!(before > 300.);
    ui.release_at(257., 177.).unwrap();
    ui.advance(std::time::Duration::from_millis(100)).unwrap();
    assert_eq!(offset(&ui), before);
}

#[test]
fn secondary_cell_activation_respects_the_existing_block_and_keep_selection() {
    let mut ui = cell_table(Direction::Ltr);
    select_cell(&mut ui, 0, "Size", Modifiers::empty());
    select_cell(&mut ui, 2, "Kind", Modifiers::SHIFT);
    let secondary = |ui: &mut Tester<Files>, row, name| {
        let (x, y) = point_at_cell(ui, row, name);
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            ui.dispatch_event(UiEvent::Pointer(PointerEvent {
                phase,
                position: Point { x, y },
                button: Some(PointerButton::Secondary),
                buttons: if phase == PointerPhase::Down { 2 } else { 0 },
                modifiers: Modifiers::empty(),
                properties: Default::default(),
            }))
            .unwrap();
        }
    };
    secondary(&mut ui, 1, "Kind");
    assert_rows(&ui, &[0, 1, 2]);
    assert_eq!(ui.view().context_cells, [(1, 2)]);
    secondary(&mut ui, 3, "Size");
    assert_rows(&ui, &[3]);
    assert_eq!(ui.view().context_cells, [(1, 2), (3, 1)]);
    ui.update_view(|view| view.keep_context_selection = true)
        .unwrap();
    secondary(&mut ui, 0, "Owner");
    assert_rows(&ui, &[3]);
    assert_eq!(ui.view().context_cells, [(1, 2), (3, 1), (0, 3)]);
}

#[test]
fn programmed_cell_range_uses_display_order_and_preserves_row_identity() {
    let mut ui = cell_table(Direction::Ltr);
    let mut columns = COLUMNS;
    columns[0].row_header = true;
    ui.update_view(|view| {
        assert!(
            view.state
                .select_columns(&columns, "size", "owner", [Key::Number(2)])
        );
        view.state.columns.order = vec!["kind", "size", "name"];
    })
    .unwrap();
    let range = ui.view().state.selected_columns(&columns);
    assert_eq!(range, ["size", "owner"]);
    let chosen: Vec<_> = ui
        .all_by_role(SemanticRole::Cell)
        .into_iter()
        .filter(|cell| cell.states.selected == Some(true))
        .map(|cell| cell.states.column_index.unwrap())
        .collect();
    assert_eq!(chosen, [1, 3]);
    assert_rows(&ui, &[2]);
}
