use plico::{Key, prelude::*};
use plico_renderer::SemanticRole;
use plico_runtime::{HostView, testing::Tester};

#[derive(Default)]
struct RowDrag {
    table: TableState,
    allow_drag: bool,
    allow_inner: bool,
    outer_over: bool,
    inner_over: bool,
    drops: Vec<(&'static str, Vec<usize>)>,
}

impl HostView for RowDrag {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        table(cx)
            .height(160.)
            .row_height(28.)
            .section_headers(|i| i == 0)
            .drag_rows(|rows| self.allow_drag.then(|| rows.to_vec()))
            .rows(
                &mut self.table,
                &[TableColumnSpec::new("row", "Rows")],
                4,
                |i| Key::Number(i as u64),
                |i| format!("Row {i}"),
                |cx, i, _| {
                    text!(cx, "Item {i}");
                },
            );

        column(cx).width(180.).height(90.).children(|cx| {
            let target = cx.drop_target::<Vec<usize>>();
            self.outer_over = target.over.is_some();
            if let Some(value) = target.dropped {
                self.drops.push(("outer", value.as_ref().clone()));
            }
            let allow_inner = self.allow_inner;
            column(cx).width(140.).height(56.).children(|cx| {
                let target =
                    cx.drop_target_if(move |items: &Vec<usize>| allow_inner && items.len() > 1);
                self.inner_over = target.over.is_some();
                if let Some(value) = target.dropped {
                    self.drops.push(("inner", value.as_ref().clone()));
                }
                button(cx).text("Target child");
            });
        });
    }
}

fn fixture() -> Tester<RowDrag> {
    let mut state = RowDrag {
        allow_drag: true,
        allow_inner: true,
        ..Default::default()
    };
    state.table.selected = Some(Key::Number(1));
    state.table.selection = Some([Key::Number(3), Key::Number(1)].into());
    let mut ui = Tester::new(state, 360, 290).unwrap();
    ui.settle().unwrap();
    ui
}

fn center(bounds: [f32; 4]) -> (f64, f64) {
    let [x1, y1, x2, y2] = bounds;
    (f64::from(x1 + x2) * 0.5, f64::from(y1 + y2) * 0.5)
}

fn start(ui: &mut Tester<RowDrag>, row: usize) -> (f64, f64) {
    let (_, y) = center(
        ui.get_by_role(SemanticRole::Row, &format!("Row {row}"))
            .unwrap()
            .bounds,
    );
    let (x, dst_y) = center(
        ui.get_by_role(SemanticRole::Button, "Target child")
            .unwrap()
            .bounds,
    );
    ui.press_at(45., y).unwrap();
    ui.move_pointer(x, dst_y).unwrap();
    ui.settle().unwrap();
    (x, dst_y)
}

#[test]
fn nearest_accepting_target_gets_selected_rows_once_in_display_order() {
    let mut ui = fixture();
    let (x, y) = start(&mut ui, 1);
    assert!(ui.view().inner_over);
    assert!(!ui.view().outer_over);
    assert!(ui.view().drops.is_empty());
    ui.release_at(x, y).unwrap();
    ui.settle().unwrap();
    assert!(!ui.view().inner_over);
    assert_eq!(ui.view().drops, [("inner", vec![1, 3])]);
}

#[test]
fn a_stationary_drag_retargets_when_the_nested_predicate_changes() {
    let mut ui = fixture();
    let (x, y) = start(&mut ui, 1);
    ui.update_view(|view| view.allow_inner = false).unwrap();
    ui.settle().unwrap();
    assert!(!ui.view().inner_over);
    assert!(ui.view().outer_over);
    ui.release_at(x, y).unwrap();
    assert_eq!(ui.view().drops, [("outer", vec![1, 3])]);
}

#[test]
fn escape_and_release_outside_cancel_the_drag() {
    let mut ui = fixture();
    let (x, y) = start(&mut ui, 2);
    assert!(ui.view().outer_over);
    ui.key("Escape").unwrap();
    ui.release_at(x, y).unwrap();
    assert!(!ui.view().outer_over);
    assert!(ui.view().drops.is_empty());

    start(&mut ui, 2);
    ui.move_pointer(330., y).unwrap();
    ui.release_at(330., y).unwrap();
    assert!(!ui.view().outer_over);
    assert!(ui.view().drops.is_empty());
}

#[test]
fn declined_payload_keeps_the_row_press() {
    let mut ui = fixture();
    ui.update_view(|view| view.allow_drag = false).unwrap();
    let (_, y) = center(ui.get_by_role(SemanticRole::Row, "Row 2").unwrap().bounds);
    ui.press_at(45., y).unwrap();
    ui.move_pointer(55., y).unwrap();
    ui.release_at(55., y).unwrap();
    assert_eq!(ui.view().table.selected, Some(Key::Number(2)));
    assert!(ui.view().drops.is_empty());
}

struct ElementDrag {
    mounted: bool,
    payload: u32,
    nested_value: bool,
    track_motion: bool,
    tracked: f64,
    source: plico::DragResponse,
    clicks: usize,
    missed: Vec<[f64; 2]>,
    over: Option<u32>,
    drops: Vec<u32>,
}

impl HostView for ElementDrag {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        if self.mounted {
            column(cx).width(160.).height(80.).children(|cx| {
                self.source = cx.drag(self.payload);
                self.missed.extend(self.source.missed);
                if self.track_motion {
                    drag_area_content(
                        cx,
                        "Drag handle",
                        |cx| {
                            text(cx, "Track motion");
                        },
                        &mut |dx, _| self.tracked += dx,
                    );
                } else if button_base(cx, "Drag handle")
                    .children(|cx| {
                        if self.nested_value {
                            cx.drag(123_u32);
                        }
                        text(cx, "Drag handle");
                    })
                    .response
                    .clicked()
                {
                    self.clicks += 1;
                }
            });
        } else {
            // Keep the target in the same window position after unmounting its source.
            column(cx).width(160.).height(80.).children(|_| {});
        }
        cx.memo((), |cx| {
            column(cx).width(210.).height(120.).children(|cx| {
                let drop = cx.drop_target::<u32>();
                self.over = drop.over.as_deref().copied();
                self.drops.extend(drop.dropped.as_deref().copied());
            });
        });
    }
}

fn element_fixture() -> Tester<ElementDrag> {
    Tester::new(
        ElementDrag {
            mounted: true,
            payload: 17,
            nested_value: false,
            track_motion: false,
            tracked: 0.,
            source: Default::default(),
            clicks: 0,
            missed: Vec::new(),
            over: None,
            drops: Vec::new(),
        },
        280,
        240,
    )
    .unwrap()
}

fn handle(ui: &Tester<ElementDrag>) -> (f64, f64) {
    center(
        ui.get_by_role(SemanticRole::Button, "Drag handle")
            .unwrap()
            .bounds,
    )
}

#[test]
fn an_ancestor_source_takes_motion_after_the_click_threshold() {
    let mut ui = element_fixture();
    let (x, y) = handle(&ui);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 2., y).unwrap();
    ui.release_at(x + 2., y).unwrap();
    assert_eq!(ui.view().clicks, 1);

    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 20., 130.).unwrap();
    assert!(ui.view().source.dragging);
    assert_eq!(ui.view().over, Some(17));
    ui.release_at(x + 20., 130.).unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().clicks, 1);
    assert!(!ui.view().source.dragging);
    assert_eq!(ui.view().drops, [17]);
}

#[test]
fn a_nested_control_that_tracks_motion_keeps_the_pointer() {
    let mut ui = element_fixture();
    ui.update_view(|view| view.track_motion = true).unwrap();
    let (x, y) = handle(&ui);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 12., y).unwrap();
    ui.release_at(x + 19., y).unwrap();
    assert_eq!(ui.view().tracked, 19.);
    ui.press_at(x, y).unwrap();
    ui.release_at(x - 3., y).unwrap();
    assert_eq!(ui.view().tracked, 16.);
    assert!(!ui.view().source.dragging);
    assert!(ui.view().missed.is_empty());
}

#[test]
fn a_nested_source_takes_precedence_over_the_wrapping_source() {
    let mut ui = element_fixture();
    ui.update_view(|view| view.nested_value = true).unwrap();
    let (x, y) = handle(&ui);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 20., 130.).unwrap();
    assert!(!ui.view().source.dragging);
    assert_eq!(ui.view().over, Some(123));
    ui.release_at(x + 20., 130.).unwrap();
    assert_eq!(ui.view().drops, [123]);
}

#[test]
fn release_outside_reports_the_point_once_but_escape_does_not() {
    use plico_runtime::testing::Command;

    let mut ui = element_fixture();
    let (x, y) = handle(&ui);
    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 20., 130.).unwrap();
    ui.execute(Command::PointerLeave).unwrap();
    assert_eq!(ui.view().over, None);
    ui.release_at(310., -6.).unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().missed, [[310., -6.]]);
    assert_eq!(ui.view().clicks, 0);

    ui.press_at(x, y).unwrap();
    ui.move_pointer(x + 20., 130.).unwrap();
    ui.key("Escape").unwrap();
    ui.release_at(x + 20., 130.).unwrap();
    assert_eq!(ui.view().missed, [[310., -6.]]);
    assert!(ui.view().drops.is_empty());
    assert_eq!(ui.view().clicks, 0);
}

#[test]
fn moving_a_plain_surface_updates_its_payload_and_survives_unmount() {
    let mut ui = element_fixture();
    ui.press_at(130., 60.).unwrap();
    ui.move_pointer(100., 130.).unwrap();
    assert!(ui.view().source.dragging);
    ui.update_view(|view| view.payload = 19).unwrap();
    assert_eq!(ui.view().over, Some(19));
    ui.update_view(|view| view.mounted = false).unwrap();
    ui.release_at(100., 130.).unwrap();
    assert_eq!(ui.view().drops, [19]);
}

#[derive(Default)]
struct DragScroll {
    over: Option<usize>,
    drop: Option<usize>,
}

impl HostView for DragScroll {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).height(40.).width(160.).children(|cx| {
            cx.drag(15_u32);
            text(cx, "Payload");
        });
        self.over = None;
        virtual_list(cx, 100, 24.).height(120.).rows(
            |i| i as u64,
            |cx, index| {
                let target = cx.drop_target::<u32>();
                if target.over.is_some() {
                    self.over = Some(index);
                }
                if target.dropped.is_some() {
                    self.drop = Some(index);
                }
                text!(cx, "Target {index}");
            },
        );
    }
}

#[test]
fn edge_scrolling_retargets_virtual_rows_under_a_stationary_pointer() {
    let mut ui = Tester::new(DragScroll::default(), 280, 220).unwrap();
    ui.settle().unwrap();
    ui.press_at(30., 20.).unwrap();
    ui.move_pointer(30., 149.).unwrap();
    let initial = ui.view().over.unwrap();
    for _ in 0..35 {
        ui.advance(std::time::Duration::from_millis(16)).unwrap();
    }
    let destination = ui.view().over.unwrap();
    assert!(destination > initial + 5);
    ui.release_at(30., 149.).unwrap();
    // Event preparation can sample a slightly different virtual viewport.
    assert!(ui.view().drop.unwrap() >= destination);
}

#[path = "value_drag/touch.rs"]
mod touch;
