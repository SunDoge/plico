use super::*;
use plico_renderer::{
    Point, PointerButton, PointerEvent, PointerPhase, PointerProperties, PointerType, UiEvent,
};
use std::time::Duration;

fn touch<V: HostView>(ui: &mut Tester<V>, phase: PointerPhase, (x, y): (f64, f64)) {
    ui.dispatch_event(UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x, y },
        button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
            .then_some(PointerButton::Primary),
        buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
        modifiers: Modifiers::empty(),
        properties: PointerProperties {
            pointer_type: PointerType::Touch,
            primary: true,
            ..Default::default()
        },
    }))
    .unwrap();
}

#[test]
fn a_nested_button_taps_normally_and_its_parent_drags_only_after_a_hold() {
    use PointerPhase::*;
    let mut ui = element_fixture();
    let point = handle(&ui);
    touch(&mut ui, Down, point);
    touch(&mut ui, Up, point);
    assert_eq!(ui.view().clicks, 1);
    touch(&mut ui, Down, point);
    touch(&mut ui, Move, (point.0 + 5., point.1));
    ui.advance(Duration::from_millis(499)).unwrap();
    assert!(!ui.view().source.dragging);
    ui.advance(Duration::from_millis(1)).unwrap();
    assert!(ui.view().source.dragging);
    touch(&mut ui, Move, (50., 130.));
    assert_eq!(ui.view().over, Some(17));
    touch(&mut ui, Up, (50., 130.));
    assert_eq!(ui.view().drops, [17]);
    assert_eq!(ui.view().clicks, 1);
    assert!(ui.view().missed.is_empty());
}

#[test]
fn early_swipe_and_canceled_hold_do_not_deliver_a_value() {
    use PointerPhase::*;
    let mut ui = element_fixture();
    let point = handle(&ui);
    for early in [true, false] {
        touch(&mut ui, Down, point);
        if early {
            touch(&mut ui, Move, (point.0, point.1 + 20.));
        }
        ui.advance(Duration::from_millis(500)).unwrap();
        touch(&mut ui, Move, (50., 130.));
        assert_eq!(ui.view().source.dragging, !early);
        touch(&mut ui, Cancel, (50., 130.));
        assert!(!ui.view().source.dragging);
        assert!(ui.view().missed.is_empty());
        assert!(ui.view().drops.is_empty());
    }
}

#[test]
fn a_held_table_row_delivers_the_selected_rows_together() {
    use PointerPhase::*;
    let mut ui = fixture();
    let (_, y) = center(ui.get_by_role(SemanticRole::Row, "Row 1").unwrap().bounds);
    let dst = center(
        ui.get_by_role(SemanticRole::Button, "Target child")
            .unwrap()
            .bounds,
    );
    touch(&mut ui, Down, (45., y));
    ui.advance(Duration::from_millis(500)).unwrap();
    touch(&mut ui, Move, dst);
    ui.settle().unwrap();
    assert!(ui.view().inner_over);
    touch(&mut ui, Up, dst);
    assert_eq!(ui.view().drops, [("inner", vec![1, 3])]);
}
