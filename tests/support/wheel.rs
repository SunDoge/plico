use plico_renderer::{GesturePhase, Modifiers, Point, UiEvent, WheelDeltaMode, WheelEvent};

pub fn scroll(position: Point, [delta_x, delta_y]: [f64; 2], mode: WheelDeltaMode) -> UiEvent {
    UiEvent::Wheel(WheelEvent {
        position,
        delta_x,
        delta_y,
        delta_mode: mode,
        phase: GesturePhase::Changed,
        modifiers: Modifiers::empty(),
    })
}
