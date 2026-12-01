use super::*;
use plico_renderer::{
    EventResponse, Modifiers, Point, PointerButton, PointerEvent, PointerPhase, PointerProperties,
    PointerType,
};
use std::{sync::atomic::Ordering::Relaxed, time::Duration};

fn finger(ui: &mut Tester<NativeSource>, phase: PointerPhase, x: f64) -> EventResponse {
    ui.dispatch_event(UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x, y: 20. },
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
    .unwrap()
}

#[test]
fn a_held_finger_hands_one_native_request_to_the_host_on_move_or_at_the_deadline() {
    use PointerPhase::*;
    for drift_before_hold in [false, true] {
        let mut ui = Tester::new(NativeSource::default(), 200, 120).unwrap();
        finger(&mut ui, Down, 20.);
        if drift_before_hold {
            assert!(finger(&mut ui, Move, 25.).start_native_drag.is_none());
        }
        ui.advance(Duration::from_millis(499)).unwrap();
        assert_eq!(ui.view().reads.load(Relaxed), 0);
        assert!(ui.take_native_drag().is_none());
        ui.advance(Duration::from_millis(1)).unwrap();
        let request = if drift_before_hold {
            ui.take_native_drag().unwrap()
        } else {
            assert!(ui.take_native_drag().is_none());
            finger(&mut ui, Move, 32.).start_native_drag.unwrap()
        };
        assert!(request.touch);
        assert_eq!(request.preview.unwrap().grab, [20, 20]);
        assert_eq!(
            request.data.read(plico::transfer::TEXT).unwrap(),
            b"from plico"
        );
        assert_eq!(ui.view().reads.load(Relaxed), 1);
        assert!(ui.take_native_drag().is_none());
        assert!(finger(&mut ui, Move, 36.).start_native_drag.is_none());
        ui.dispatch_event(UiEvent::NativeDrag(NativeDragEvent::Finished {
            id: request.id,
            outcome: NativeDragOutcome::Canceled,
        }))
        .unwrap();
        finger(&mut ui, Up, 36.);
        assert_eq!(ui.view().clicks, 0);
        assert_eq!(ui.view().outcomes, [NativeDragOutcome::Canceled]);
    }
}

#[test]
fn a_tap_swipe_or_canceled_hold_never_reads_native_data() {
    use PointerPhase::*;
    let mut ui = Tester::new(NativeSource::default(), 200, 120).unwrap();
    finger(&mut ui, Down, 20.);
    finger(&mut ui, Up, 20.);
    assert_eq!(ui.view().clicks, 1);
    finger(&mut ui, Down, 20.);
    finger(&mut ui, Move, 32.);
    ui.advance(Duration::from_millis(500)).unwrap();
    finger(&mut ui, Up, 32.);
    finger(&mut ui, Down, 20.);
    finger(&mut ui, Move, 25.);
    ui.advance(Duration::from_millis(500)).unwrap();
    finger(&mut ui, Cancel, 25.);
    assert!(ui.take_native_drag().is_none());
    assert_eq!(ui.view().reads.load(Relaxed), 0);
    assert_eq!(ui.view().clicks, 1);
}
