use plico_renderer::{Modifiers, Point, PointerButton, PointerEvent, PointerPhase, UiEvent};

pub fn event(
    phase: PointerPhase,
    position: Point,
    button: Option<PointerButton>,
    buttons: u32,
    modifiers: Modifiers,
) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position,
        button,
        buttons,
        modifiers,
        properties: Default::default(),
    })
}
