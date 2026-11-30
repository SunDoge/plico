use plico::{Key, prelude::*};
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};

const COLUMNS: [TableColumnSpec<'static>; 2] = [
    TableColumnSpec {
        width: 120.,
        ..TableColumnSpec::new("name", "Name")
    },
    TableColumnSpec {
        width: 150.,
        ..TableColumnSpec::new("value", "Value")
    },
];

struct ReorderTable {
    state: TableState,
    keys: Vec<u64>,
    drops: Vec<TableReorder>,
    fixed: bool,
    sections: bool,
}

impl HostView for ReorderTable {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let keys = &self.keys;
        let mut table = table(cx).height(228.).reorderable(true);
        if self.fixed {
            table = table.row_height(32.);
        }
        if self.sections {
            table = table.section_headers(|index| index == 0 || index == 3);
        }
        let response = table.rows(
            &mut self.state,
            &COLUMNS,
            keys.len(),
            |i| Key::Number(keys[i]),
            |i| format!("Entry {}", keys[i]),
            |cx, i, column| {
                if !self.fixed && i == 0 && column == 0 {
                    text(
                        cx,
                        "A wrapped description with enough words for several lines of text.",
                    );
                } else {
                    text!(cx, "{} / {}", keys[i], column);
                }
            },
        );
        self.drops.extend(response.reordered);
    }
}

fn fixture(fixed: bool, sections: bool, count: u64) -> Tester<ReorderTable> {
    let mut state = TableState::default();
    state.selection = Some(Default::default());
    let mut ui = Tester::new(
        ReorderTable {
            state,
            keys: (0..count).collect(),
            drops: Vec::new(),
            fixed,
            sections,
        },
        320,
        260,
    )
    .unwrap();
    ui.settle().unwrap();
    ui
}

fn bounds(ui: &Tester<ReorderTable>, key: u64) -> [f32; 4] {
    ui.get_by_role(SemanticRole::Row, &format!("Entry {key}"))
        .unwrap()
        .bounds
}

fn row_center(ui: &Tester<ReorderTable>, key: u64) -> f64 {
    let [_, top, _, bottom] = bounds(ui, key);
    f64::from((top + bottom) * 0.5)
}

#[test]
fn selected_rows_drop_in_display_order_and_section_titles_cannot_be_dragged() {
    let mut ui = fixture(true, true, 20);
    ui.update_view(|view| {
        view.state.selected = Some(Key::Number(2));
        view.state.selection = Some([Key::Number(4), Key::Number(2)].into());
    })
    .unwrap();
    // Section title at physical row zero.
    ui.press_at(85., 48.).unwrap();
    ui.move_pointer(85., 175.).unwrap();
    ui.release_at(85., 175.).unwrap();
    assert!(ui.view().drops.is_empty());

    let from = row_center(&ui, 2);
    let to = f64::from(bounds(&ui, 5)[1] + 4.);
    ui.press_at(85., from).unwrap();
    ui.move_pointer(85., to).unwrap();
    assert!(ui.view().drops.is_empty());
    ui.release_at(85., to).unwrap();
    assert_eq!(
        ui.view().drops,
        [TableReorder {
            rows: vec![2, 4],
            before: 5
        }]
    );
    assert_eq!(ui.view().state.selected, Some(Key::Number(2)));
}

#[test]
fn variable_rows_use_the_measured_midpoint_and_the_column_header_is_no_drop_zone() {
    let mut ui = fixture(false, false, 15);
    let source = row_center(&ui, 2);
    let [_, top, _, bottom] = bounds(&ui, 0);
    assert!(bottom - top > 32.);
    let after_first = f64::from((top + bottom) * 0.5 + 5.);
    ui.press_at(85., source).unwrap();
    ui.move_pointer(85., after_first).unwrap();
    ui.release_at(85., after_first).unwrap();
    assert_eq!(
        ui.view().drops,
        [TableReorder {
            rows: vec![2],
            before: 1
        }]
    );

    ui.press_at(85., source).unwrap();
    ui.move_pointer(85., 16.).unwrap();
    ui.release_at(85., 16.).unwrap();
    assert_eq!(ui.view().drops.len(), 1);
}

#[test]
fn dragging_near_the_edge_outlives_virtualized_source_and_cancels_on_escape() {
    let mut ui = fixture(true, false, 200);
    ui.press_at(85., row_center(&ui, 0)).unwrap();
    ui.move_pointer(85., 225.).unwrap();
    for _ in 0..45 {
        ui.advance(std::time::Duration::from_millis(16)).unwrap();
    }
    assert!(ui.get_by_role(SemanticRole::Row, "Entry 0").is_err());
    ui.release_at(85., 225.).unwrap();
    let [drop] = ui.view().drops.as_slice() else {
        panic!("expected one row drop")
    };
    assert_eq!(drop.rows, [0]);
    assert!(drop.before > 12);

    ui.press_at(85., 125.).unwrap();
    ui.move_pointer(85., 164.).unwrap();
    ui.key("Escape").unwrap();
    ui.release_at(85., 164.).unwrap();
    assert_eq!(ui.view().drops.len(), 1);
}

#[test]
fn blank_space_appends_and_the_dragged_item_follows_its_key() {
    let mut ui = fixture(true, false, 5);
    ui.press_at(85., row_center(&ui, 0)).unwrap();
    ui.move_pointer(85., 211.).unwrap();
    ui.update_view(|view| view.keys.swap(0, 3)).unwrap();
    ui.release_at(85., 211.).unwrap();
    assert_eq!(
        ui.view().drops,
        [TableReorder {
            rows: vec![3],
            before: 5
        }]
    );
}
