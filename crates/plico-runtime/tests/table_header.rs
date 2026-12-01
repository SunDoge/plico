use plico::prelude::*;
use plico_renderer::{
    Point, PointerButton, PointerEvent, PointerPhase, SemanticRole, UiEvent, WindowMetrics,
    platform::{
        EffectCompletion, EffectId, EffectPayload, EffectRequest, EffectResult, EffectScope,
        initial_window_resource_key,
    },
};
use plico_runtime::{HostView, testing::Tester};

const COLUMNS: [TableColumnSpec<'static>; 3] = [
    TableColumnSpec {
        width: 120.,
        sortable: true,
        ..TableColumnSpec::new("name", "Name")
    },
    TableColumnSpec {
        width: 120.,
        ..TableColumnSpec::new("size", "Size")
    },
    TableColumnSpec {
        width: 100.,
        ..TableColumnSpec::new("kind", "Kind")
    },
];

#[derive(Default)]
struct HeaderTable {
    table: TableState,
    opened: Vec<Option<usize>>,
    commands: Vec<TableHeaderCommand>,
    effect: Option<EffectRequest>,
    view_completions: Vec<EffectId>,
    hovered: Option<usize>,
    direction: Direction,
}

impl HostView for HeaderTable {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.hovered = None;
        let response = table(cx)
            .height(180.)
            .direction(self.direction)
            .header_cell(|cx, column| {
                text!(cx, "Details {column}").font_size(10).ellipsis(true);
                if cx.hovered() {
                    self.hovered = Some(column);
                }
            })
            .header_menu(|column| {
                self.opened.push(column);
                if column == Some(2) {
                    return Vec::new();
                }
                vec![ContextMenuItem::Item {
                    id: "details".into(),
                    label: "Show details".into(),
                    enabled: true,
                    checked: false,
                }]
            })
            .rows(
                &mut self.table,
                &COLUMNS,
                10,
                |row| (row as u64).into(),
                |row| format!("File {row}"),
                |cx, row, column| {
                    text!(cx, "{row}/{column}");
                },
            );
        self.commands.extend(response.header_command);
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.effect.take()
    }

    fn complete_effect(&mut self, completion: EffectCompletion) -> bool {
        self.view_completions.push(completion.id);
        true
    }
}

fn pointer(ui: &mut Tester<HeaderTable>, phase: PointerPhase, x: f64) {
    ui.dispatch_event(UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x, y: 16. },
        button: Some(PointerButton::Secondary),
        buttons: if phase == PointerPhase::Down { 2 } else { 0 },
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    }))
    .unwrap();
}

fn right_click(ui: &mut Tester<HeaderTable>, x: f64) {
    pointer(ui, PointerPhase::Down, x);
    assert!(ui.take_effect().is_none());
    pointer(ui, PointerPhase::Up, x);
}

fn center(ui: &Tester<HeaderTable>, column: &str) -> f64 {
    let bounds = ui
        .get_by_role(SemanticRole::ColumnHeader, column)
        .unwrap()
        .bounds;
    f64::from((bounds[0] + bounds[2]) * 0.5)
}

fn choose(ui: &mut Tester<HeaderTable>, request: EffectRequest) {
    ui.complete_effect(EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("details".into())),
    })
    .unwrap();
}

#[test]
fn header_content_and_command_follow_original_column_after_reorder() {
    for direction in [Direction::Ltr, Direction::Rtl] {
        let mut ui = Tester::new(
            HeaderTable {
                direction,
                ..Default::default()
            },
            480,
            220,
        )
        .unwrap();
        ui.update_view(|view| {
            view.table.columns.order = vec!["size", "kind", "name"];
            view.table.sort = vec![TableSort {
                column: "name",
                descending: true,
            }];
        })
        .unwrap();
        let details = ui.get_by_role(SemanticRole::Label, "Details 0").unwrap();
        let name = ui.get_by_role(SemanticRole::ColumnHeader, "Name").unwrap();
        assert!(details.bounds[0] >= name.bounds[0] && details.bounds[0] < name.bounds[2]);
        let x = center(&ui, "Name");
        ui.move_pointer(x, 16.).unwrap();
        assert_eq!(ui.view().hovered, Some(0));
        right_click(&mut ui, x);
        assert_eq!(ui.view().opened, [Some(0)]);
        let menu = ui.take_effect().unwrap();
        assert!(
            matches!(&menu.payload, EffectPayload::ContextMenuShow(menu) if menu.items.len() == 1)
        );
        ui.update_view(|view| view.table.columns.order = vec!["name", "size", "kind"])
            .unwrap();
        choose(&mut ui, menu);
        assert_eq!(
            ui.view().commands,
            [TableHeaderCommand {
                column: Some(0),
                command: "details".into()
            }]
        );
        assert!(ui.view().table.sort[0].descending);
    }
}

#[test]
fn blank_header_has_no_index_and_empty_and_canceled_menus_emit_nothing() {
    let mut ui = Tester::new(HeaderTable::default(), 480, 220).unwrap();
    right_click(&mut ui, 425.);
    assert_eq!(ui.view().opened, [None]);
    let menu = ui.take_effect().unwrap();
    choose(&mut ui, menu);
    assert_eq!(ui.view().commands[0].column, None);

    let x = center(&ui, "Kind");
    right_click(&mut ui, x);
    assert_eq!(ui.view().opened, [None, Some(2)]);
    assert!(ui.take_effect().is_none());
    pointer(&mut ui, PointerPhase::Down, 425.);
    let x = center(&ui, "Name");
    pointer(&mut ui, PointerPhase::Up, x);
    assert_eq!(ui.view().opened, [None, Some(2)]);
    assert!(ui.take_effect().is_none());

    let size = ui
        .get_by_role(SemanticRole::ColumnHeader, "Size")
        .unwrap()
        .bounds;
    right_click(&mut ui, f64::from(size[2] - 2.));
    assert_eq!(ui.view().opened.last(), Some(&Some(1)));
    assert!(ui.take_effect().is_some());
}

#[test]
fn context_menu_uses_host_window_and_cannot_capture_a_view_effect_completion() {
    let mut ui = Tester::new(HeaderTable::default(), 480, 220).unwrap();
    let window_key = initial_window_resource_key(4);
    ui.dispatch_event(UiEvent::WindowMetrics(WindowMetrics {
        window_key,
        ..Default::default()
    }))
    .unwrap();
    right_click(&mut ui, 40.);
    let menu = ui.take_effect().unwrap();
    assert_eq!(menu.scope, EffectScope::Window(window_key));
    assert!(
        matches!(&menu.payload, EffectPayload::ContextMenuShow(menu) if menu.window_id == window_key)
    );
    ui.update_view(|view| {
        view.effect = Some(EffectRequest {
            id: menu.id,
            scope: EffectScope::Runtime,
            payload: EffectPayload::ClipboardRead,
        });
    })
    .unwrap();
    let app = ui.take_effect().unwrap();
    assert_ne!(app.id, menu.id);
    ui.complete_effect(EffectCompletion {
        id: app.id,
        op: app.payload.op(),
        result: EffectResult::ClipboardText(None),
    })
    .unwrap();
    assert_eq!(ui.view().view_completions, [menu.id]);
    choose(&mut ui, menu);
    assert_eq!(ui.view().commands.len(), 1);
    assert_eq!(ui.view().view_completions.len(), 1);
}

#[test]
fn menu_inspection_preserves_unrelated_effects_and_raw_menu_dispatch() {
    let mut ui = Tester::new(HeaderTable::default(), 480, 220).unwrap();
    ui.update_view(|view| {
        view.effect = Some(EffectRequest {
            id: EffectId(77),
            scope: EffectScope::Runtime,
            payload: EffectPayload::ClipboardRead,
        });
    })
    .unwrap();
    assert_eq!(ui.menu().unwrap(), None);
    pointer(&mut ui, PointerPhase::Down, 40.);
    pointer(&mut ui, PointerPhase::Up, 40.);
    assert_eq!(ui.menu().unwrap(), Some(vec!["Show details".into()]));
    let clipboard = ui.take_effect().unwrap();
    assert_eq!(clipboard.payload, EffectPayload::ClipboardRead);
    let menu = ui.take_effect().unwrap();
    assert!(ui.menu().unwrap().is_none());
    choose(&mut ui, menu);
    assert_eq!(ui.view().commands.len(), 1);
    ui.complete_effect(EffectCompletion {
        id: clipboard.id,
        op: clipboard.payload.op(),
        result: EffectResult::ClipboardText(None),
    })
    .unwrap();
    assert_eq!(ui.view().view_completions, [EffectId(77)]);
}
