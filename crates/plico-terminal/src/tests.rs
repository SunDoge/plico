use super::*;

use plico_renderer::{ClipboardRequest, KeyEvent, KeyLocation, Modifiers, Point, PointerEvent};

fn pointer(phase: PointerPhase, x: f64, y: f64, buttons: u32) -> UiEvent {
    pointer_with_modifiers(phase, x, y, buttons, Modifiers::default())
}

fn pointer_with_modifiers(
    phase: PointerPhase,
    x: f64,
    y: f64,
    buttons: u32,
    modifiers: Modifiers,
) -> UiEvent {
    UiEvent::Pointer(PointerEvent {
        phase,
        position: Point { x, y },
        button: Some(PointerButton::Primary),
        buttons,
        modifiers,
        properties: Default::default(),
    })
}

mod input_cases;
mod lifecycle_cases;
mod prompt_cases;
mod selection_cases;
