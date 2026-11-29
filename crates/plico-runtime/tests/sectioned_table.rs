use plico::{Key, prelude::*};
use plico_renderer::{
    GesturePhase, KeyEvent, KeyLocation, KeyPhase, Point, SemanticRole, UiEvent, WheelDeltaMode,
    WheelEvent,
};
use plico_runtime::{HostView, testing::Tester};

const ROWS: usize = 51;
const COLUMNS: [TableColumnSpec<'static>; 2] = [
    TableColumnSpec {
        width: 140.,
        ..TableColumnSpec::new("name", "Name")
    },
    TableColumnSpec {
        width: 128.,
        ..TableColumnSpec::new("size", "Size")
    },
];

fn is_header(row: usize) -> bool {
    row.is_multiple_of(10)
}

struct Sectioned {
    table: TableState,
    fixed: bool,
    cells: bool,
    submitted: Vec<Key>,
}

impl HostView for Sectioned {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let mut table = table(cx)
            .height(192.)
            .virtual_columns(true)
            .aria_label("Files")
            .section_headers(is_header)
            .cell_select(self.cells);
        if self.fixed {
            table = table.row_height(32.);
        }
        let response = table.rows(
            &mut self.table,
            &COLUMNS,
            ROWS,
            |row| Key::Number(row as u64),
            |row| format!("File {row}"),
            |cx, row, column| {
                if is_header(row) {
                    assert_eq!(column, 0);
                    text!(cx, "Section {}", row / 10);
                } else {
                    text!(cx, "File {} data {}", row, column);
                }
            },
        );
        self.submitted.extend(response.submitted);
    }
}

fn table_for_test(fixed: bool, cells: bool) -> Tester<Sectioned> {
    let mut table = TableState::default();
    table.selection = Some(Default::default());
    let mut ui = Tester::new(
        Sectioned {
            table,
            fixed,
            cells,
            submitted: vec![],
        },
        300,
        220,
    )
    .unwrap();
    ui.settle().unwrap();
    ui
}

fn scroll(ui: &mut Tester<Sectioned>, delta: f64) {
    ui.dispatch_event(UiEvent::Wheel(WheelEvent {
        position: Point { x: 123., y: 100. },
        delta_x: 0.,
        delta_y: delta,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    }))
    .unwrap();
    ui.settle().unwrap();
}

fn key(ui: &mut Tester<Sectioned>, name: &str, modifiers: Modifiers) {
    ui.dispatch_event(UiEvent::Key(KeyEvent {
        phase: KeyPhase::Down,
        key: name.into(),
        code: name.into(),
        key_without_modifiers: name.into(),
        text: None,
        text_with_all_modifiers: None,
        location: KeyLocation::Standard,
        modifiers,
        repeat: false,
        synthetic: false,
    }))
    .unwrap();
}

#[test]
fn heading_spans_the_table_stays_mounted_and_occludes_rows() {
    for fixed in [true, false] {
        let mut ui = table_for_test(fixed, false);
        let first = ui.get_by_role(SemanticRole::Label, "Section 0").unwrap();
        let width = ui
            .placed_nodes()
            .iter()
            .find(|node| node.paint.sticky_insets.top().is_some())
            .map(|node| node.rect[2] - node.rect[0])
            .unwrap();
        assert!(width >= 268.);
        assert!(ui.placed_nodes().iter().any(|node| {
            node.paint.text.as_deref() == Some("Section 0") && node.paint.font_weight == 600.
        }));
        scroll(&mut ui, 160.);
        let pinned = ui.get_by_role(SemanticRole::Label, "Section 0").unwrap();
        assert_eq!(pinned.id, first.id);
        assert!((pinned.bounds[1] - first.bounds[1]).abs() < 0.6);
        let y = f64::from((pinned.bounds[1] + pinned.bounds[3]) / 2.);
        ui.press_at(180., y).unwrap();
        ui.release_at(180., y).unwrap();
        assert_eq!(ui.view().table.selected, None);
    }
}

#[test]
fn next_section_pushes_the_previous_heading_over_the_body() {
    let mut ui = table_for_test(true, false);
    scroll(&mut ui, 306.);
    let mut headers: Vec<_> = ui
        .placed_nodes()
        .iter()
        .filter(|node| node.paint.sticky_insets.top().is_some())
        .collect();
    headers.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
    assert_eq!(headers.len(), 2);
    assert!((headers[0].rect[3] - headers[1].rect[1]).abs() < 0.5);
    assert!(headers[0].rect[1] < 32.);
    assert!(headers.iter().all(|node| node.paint.z_index > 0));
    assert_eq!(
        ui.get_by_role(SemanticRole::ColumnHeader, "Name")
            .unwrap()
            .bounds[1],
        0.
    );
}

#[test]
fn keyboard_and_cell_ranges_skip_section_rows() {
    for cells in [false, true] {
        let mut ui = table_for_test(true, cells);
        ui.key("Tab").unwrap();
        ui.key("Home").unwrap();
        assert_eq!(ui.view().table.selected, Some(Key::Number(1)));
        for _ in 0..9 {
            key(&mut ui, "ArrowDown", Modifiers::SHIFT);
        }
        assert_eq!(ui.view().table.selected, Some(Key::Number(11)));
        let chosen = ui.view().table.selection.as_ref().unwrap();
        assert_eq!(chosen.len(), 10);
        assert!(!chosen.contains(&Key::Number(10)));
        ui.key("End").unwrap();
        assert_eq!(ui.view().table.selected, Some(Key::Number(49)));
        ui.key("Enter").unwrap();
        assert_eq!(ui.view().submitted, [Key::Number(49)]);
        let primary = if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        };
        key(&mut ui, "a", primary);
        let chosen = ui.view().table.selection.as_ref().unwrap();
        assert_eq!(chosen.len(), 45);
        assert!(
            chosen
                .iter()
                .all(|key| matches!(key, Key::Number(row) if !row.is_multiple_of(10)))
        );
        ui.key("Home").unwrap();
        let row = ui.get_by_role(SemanticRole::Row, "File 1").unwrap();
        let header = ui.get_by_role(SemanticRole::Label, "Section 0").unwrap();
        assert!(row.bounds[1] >= header.bounds[3]);
    }
}
