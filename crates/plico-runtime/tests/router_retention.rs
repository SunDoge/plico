//! History retention through native text and scroll input (MyGO ui/router_test.go).
use plico::prelude::*;
use plico_renderer::{
    GesturePhase, Modifiers, Point, SemanticRole, UiEvent, WheelDeltaMode, WheelEvent,
};
use plico_runtime::{HostView, testing::Tester};

struct Pages(Router<usize>);
impl HostView for Pages {
    fn show(&mut self, cx: &mut UiContext) {
        column(cx).height_percent(100.).children(|cx| {
            button(cx).text("Outside");
            self.0.view().show(cx, |cx, page| {
                if page == 0 {
                    let draft = cx.state(TextBuffer::new).get();
                    text_input(cx, "Draft", &draft).response();
                    column(cx).height(100.).scroll_y(true).children(|cx| {
                        for i in 0..20 {
                            text!(cx, "Line {i}").height(24.).shrink(0.);
                        }
                    });
                } else {
                    text!(cx, "Page {page}");
                }
            });
        });
    }
}

#[test]
fn sparse_history_preserves_native_draft_and_scroll_then_evicts_after_ten_built_neighbors() {
    let mut router = Router::new(0usize);
    router.transition = RouterTransition::None;
    let mut ui = Tester::new(Pages(router), 400, 360).unwrap();
    ui.click("Draft").unwrap();
    ui.type_text("unfinished").unwrap();
    ui.click("Outside").unwrap();
    let line = ui.find("Line 1").unwrap();
    ui.dispatch_event(UiEvent::Wheel(WheelEvent {
        position: Point {
            x: f64::from(line.bounds[0] + 2.),
            y: f64::from(line.bounds[1] + 2.),
        },
        delta_x: 0.,
        delta_y: 60.,
        delta_mode: WheelDeltaMode::Pixel,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    }))
    .unwrap();
    let offset = |ui: &Tester<Pages>| {
        ui.placed_nodes()
            .iter()
            .map(|n| n.scroll.offset[1])
            .fold(0., f32::max)
    };
    let before = offset(&ui);
    assert!(before > 0.);
    ui.update_view(|pages| {
        for n in 1..=15 {
            pages.0.go(n);
        }
    })
    .unwrap();
    ui.update_view(|pages| pages.0.go_by(-15)).unwrap();
    let draft = ui.get_by_role(SemanticRole::TextInput, "Draft").unwrap();
    assert_eq!(draft.value.as_deref(), Some("unfinished"));
    assert_eq!(offset(&ui), before);

    for n in 1..=11 {
        ui.update_view(|pages| pages.0.go(n)).unwrap();
    }
    ui.update_view(|pages| pages.0.go_by(-11)).unwrap();
    let draft = ui.get_by_role(SemanticRole::TextInput, "Draft").unwrap();
    assert_eq!(draft.value.as_deref(), Some(""));
    assert_eq!(offset(&ui), 0.);
}
