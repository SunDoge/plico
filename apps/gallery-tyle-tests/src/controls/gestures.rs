use super::*;
use plico_renderer::{GestureEvent, Point, PointerPhase, UiEvent, platform::event::GesturePhase};

fn input(event: UiEvent) {
    UI.with_borrow_mut(|ui| {
        let t = ui.as_mut().unwrap();
        let _ = t.source.prepare_for_event(&mut t.text);
        t.dispatch_event(event);
    });
}

#[tyle::export]
pub fn touch_at(phase: String, x: f64, y: f64, contact: u32, primary: bool) {
    assert!(x.is_finite() && y.is_finite());
    let phase = match phase.as_str() {
        "down" => PointerPhase::Down,
        "move" => PointerPhase::Move,
        "up" => PointerPhase::Up,
        "cancel" => PointerPhase::Cancel,
        _ => panic!("unknown touch phase: {phase}"),
    };
    input(UiEvent::touch(phase, Point { x, y }, contact, primary));
}

fn stage(name: &str) -> GesturePhase {
    match name {
        "started" => GesturePhase::Started,
        "changed" => GesturePhase::Changed,
        "ended" => GesturePhase::Ended,
        "cancelled" => GesturePhase::Cancelled,
        _ => panic!("unknown gesture stage: {name}"),
    }
}

#[tyle::export]
pub fn pinch(delta: f64, phase: String) {
    input(UiEvent::Gesture(GestureEvent::Pinch {
        delta,
        position: None,
        phase: stage(&phase),
    }));
}

#[tyle::export]
pub fn pan(dx: f64, dy: f64, phase: String) {
    input(UiEvent::Gesture(GestureEvent::Pan {
        position: None,
        delta_x: dx,
        delta_y: dy,
        phase: stage(&phase),
    }));
}

#[tyle::export]
pub fn smart_zoom() {
    input(UiEvent::Gesture(GestureEvent::DoubleTap));
}
