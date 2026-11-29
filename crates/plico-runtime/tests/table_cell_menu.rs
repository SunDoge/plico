use plico::{Key, prelude::*};
use plico_renderer::{
    GesturePhase, Point, PointerButton, PointerEvent, PointerPhase, SemanticRole, UiEvent,
    WheelDeltaMode, WheelEvent,
    platform::{EffectCompletion, EffectPayload, EffectRequest, EffectResult},
};
use plico_runtime::{HostView, testing::Tester};

const COLUMNS: [TableColumnSpec<'static>; 2] = [
    TableColumnSpec {
        width: 120.,
        frozen: true,
        ..TableColumnSpec::new("name", "Name")
    },
    TableColumnSpec {
        width: 140.,
        ..TableColumnSpec::new("size", "Size")
    },
];

fn command(id: &str) -> ContextMenuItem {
    ContextMenuItem::Item {
        id: id.into(),
        label: id.into(),
        enabled: true,
        checked: false,
    }
}

struct MenuTable {
    table: TableState,
    order: Vec<u64>,
    selectable: bool,
    select_cells: bool,
    keep_selection: bool,
    nested: bool,
    requests: Vec<(usize, usize)>,
    commands: Vec<TableCellCommand>,
    nested_commands: Vec<String>,
}

impl HostView for MenuTable {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let response = table(cx)
            .height(176.)
            .row_height(32.)
            .selectable(self.selectable)
            .cell_select(self.select_cells)
            .menu_keeps_selection(self.keep_selection)
            .cell_menu(|row, column| {
                self.requests.push((row, column));
                if column == 1 {
                    vec![command("Cell command")]
                } else {
                    Vec::new()
                }
            })
            .rows(
                &mut self.table,
                &COLUMNS,
                self.order.len(),
                |row| Key::Number(self.order[row]),
                |row| format!("Row {}", self.order[row]),
                |cx, row, col| {
                    if self.nested && row == 0 && col == 1 {
                        column(cx).width(70.).children(|cx| {
                            text(cx, "Nested");
                            if let Some(command) =
                                cx.context_menu(|| vec![command("Nested command")])
                            {
                                self.nested_commands.push(command.command);
                            }
                        });
                    } else {
                        text!(cx, "{row}/{col}");
                    }
                },
            );
        self.commands.extend(response.cell_command);
    }
}

fn fixture(selectable: bool, select_cells: bool, nested: bool) -> Tester<MenuTable> {
    let mut table = TableState::default();
    if selectable {
        table.selection = Some(Default::default());
    }
    let mut ui = Tester::new(
        MenuTable {
            table,
            order: (10..110).collect(),
            selectable,
            select_cells,
            keep_selection: false,
            nested,
            requests: Vec::new(),
            commands: Vec::new(),
            nested_commands: Vec::new(),
        },
        300,
        200,
    )
    .unwrap();
    ui.settle().unwrap();
    ui
}

fn secondary(ui: &mut Tester<MenuTable>, phase: PointerPhase, point: Point) {
    ui.dispatch_event(UiEvent::Pointer(PointerEvent {
        phase,
        position: point,
        button: Some(PointerButton::Secondary),
        buttons: if phase == PointerPhase::Down { 2 } else { 0 },
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    }))
    .unwrap();
}

fn right_click(ui: &mut Tester<MenuTable>, point: Point) {
    secondary(ui, PointerPhase::Down, point);
    assert!(ui.take_effect().is_none());
    secondary(ui, PointerPhase::Up, point);
}

fn choose(ui: &mut Tester<MenuTable>, request: EffectRequest, command: &str) {
    assert!(
        matches!(&request.payload, EffectPayload::ContextMenuShow(menu)
        if matches!(menu.items.as_slice(), [ContextMenuItem::Item { id, .. }] if id == command))
    );
    ui.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(Some(command.into())),
    })
    .unwrap();
}

#[test]
fn padding_is_a_menu_target_without_selection_and_result_tracks_item_after_unmount() {
    let mut ui = fixture(false, false, false);
    right_click(&mut ui, Point { x: 258., y: 81. });
    assert_eq!(ui.view().requests, [(1, 1)]);
    let menu = ui.take_effect().unwrap();
    assert_eq!(ui.view().table.selected, None);
    ui.update_view(|view| view.order.swap(1, 80)).unwrap();
    ui.dispatch_event(UiEvent::Wheel(WheelEvent {
        position: Point { x: 180., y: 100. },
        delta_x: 0.,
        delta_y: 640.,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    }))
    .unwrap();
    choose(&mut ui, menu, "Cell command");
    assert_eq!(
        ui.view().commands,
        [TableCellCommand {
            row: 80,
            row_key: Key::Number(11),
            column: 1,
            command: "Cell command".into(),
        }]
    );
}

#[test]
fn empty_menu_and_press_release_on_different_cells_do_not_open() {
    let mut ui = fixture(false, false, false);
    right_click(&mut ui, Point { x: 115., y: 49. });
    assert_eq!(ui.view().requests, [(0, 0)]);
    assert!(ui.take_effect().is_none());
    secondary(&mut ui, PointerPhase::Down, Point { x: 258., y: 49. });
    secondary(&mut ui, PointerPhase::Up, Point { x: 258., y: 81. });
    assert_eq!(ui.view().requests, [(0, 0)]);
    assert!(ui.take_effect().is_none());
}

#[test]
fn nested_menu_takes_precedence_and_cell_selection_updates_before_opening() {
    let mut ui = fixture(true, true, true);
    let label = ui.get_by_role(SemanticRole::Label, "Nested").unwrap();
    let point = Point {
        x: f64::from((label.bounds[0] + label.bounds[2]) * 0.5),
        y: 49.,
    };
    secondary(&mut ui, PointerPhase::Down, point);
    assert_eq!(ui.view().table.selected, Some(Key::Number(10)));
    assert_eq!(ui.view().table.selected_columns(&COLUMNS), ["size"]);
    secondary(&mut ui, PointerPhase::Up, point);
    let menu = ui.take_effect().unwrap();
    choose(&mut ui, menu, "Nested command");
    assert_eq!(ui.view().nested_commands, ["Nested command"]);
    assert!(ui.view().requests.is_empty());
    assert!(ui.view().commands.is_empty());

    ui.update_view(|view| view.keep_selection = true).unwrap();
    right_click(&mut ui, Point { x: 258., y: 81. });
    let menu = ui.take_effect().unwrap();
    choose(&mut ui, menu, "Cell command");
    assert_eq!(ui.view().table.selected, Some(Key::Number(10)));
    assert_eq!(ui.view().commands[0].row_key, Key::Number(11));
}
