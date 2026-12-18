//! Only terminal input crosses a surface-generation boundary.
use plico_renderer::{
    GestureEvent, GesturePhase, ImeEvent, KeyPhase, NativeDragEvent, PointerPhase,
    TabletPadControl, UiEvent,
};
use plico_window::WindowEvents;

fn cancel(phase: &mut GesturePhase) -> bool {
    if matches!(phase, GesturePhase::Ended | GesturePhase::Cancelled) {
        *phase = GesturePhase::Cancelled;
        true
    } else {
        false
    }
}

fn cleanup(event: &mut UiEvent) -> bool {
    use TabletPadControl::*;
    match event {
        UiEvent::Focus(false) | UiEvent::Ime(ImeEvent::Disabled) => true,
        UiEvent::ModifiersChanged(modifiers) => modifiers.is_empty(),
        UiEvent::Key(key) if key.phase == KeyPhase::Up => {
            key.synthetic = true;
            key.text = None;
            key.text_with_all_modifiers = None;
            key.modifiers = Default::default();
            true
        }
        UiEvent::Pointer(pointer) => match pointer.phase {
            PointerPhase::Up | PointerPhase::Cancel => {
                pointer.phase = PointerPhase::Cancel;
                pointer.button = None;
                pointer.buttons = 0;
                true
            }
            PointerPhase::Leave => true,
            _ => false,
        },
        UiEvent::TabletPad(event) => {
            let Some(terminal) = event.through_modal() else {
                return false;
            };
            if matches!(terminal.control, Focus(true) | Mode { .. }) {
                return false;
            }
            *event = terminal;
            true
        }
        UiEvent::Gesture(
            GestureEvent::Pinch { phase, .. }
            | GestureEvent::Pan { phase, .. }
            | GestureEvent::Rotation { phase, .. }
            | GestureEvent::Hold { phase, .. },
        ) => cancel(phase),
        UiEvent::Wheel(wheel) => {
            if !cancel(&mut wheel.phase) {
                return false;
            }
            wheel.delta_x = 0.;
            wheel.delta_y = 0.;
            true
        }
        UiEvent::NativeDrag(drag) => match drag {
            NativeDragEvent::Drop { drop, .. } => {
                *drop = None;
                true
            }
            NativeDragEvent::Leave(_) | NativeDragEvent::Finished { .. } => true,
            _ => false,
        },
        _ => false,
    }
}

pub(crate) fn retain_teardown_events(events: &mut WindowEvents) {
    let mut cancelled = Vec::new();
    events.0.retain_mut(|packet| {
        if !cleanup(&mut packet.event) {
            return false;
        }
        if let UiEvent::Pointer(pointer) = &packet.event
            && pointer.phase == PointerPhase::Cancel
        {
            if cancelled.contains(&pointer.properties.id) {
                return false;
            }
            cancelled.push(pointer.properties.id);
        }
        true
    });
}

#[test]
fn queued_release_is_cancelled_once_without_replaying_the_press() {
    use plico_renderer::{Point, PointerButton, PointerEvent, PointerProperties};
    let mut events = WindowEvents::default();
    for phase in [PointerPhase::Down, PointerPhase::Up, PointerPhase::Cancel] {
        events.push(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point { x: 8., y: 9. },
            button: Some(PointerButton::Primary),
            buttons: PointerButton::Primary.mask(),
            modifiers: Default::default(),
            properties: PointerProperties::default(),
        }));
    }
    retain_teardown_events(&mut events);
    let [event] = events.0.as_slice() else {
        panic!("expected one terminal event");
    };
    let UiEvent::Pointer(pointer) = &event.event else {
        panic!("expected pointer cancellation");
    };
    assert_eq!(pointer.phase, PointerPhase::Cancel);
    assert_eq!(pointer.button, None);
    assert_eq!(pointer.buttons, 0);
}
