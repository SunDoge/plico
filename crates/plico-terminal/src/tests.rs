use super::*;

use plico_renderer::{ClipboardRequest, KeyEvent, KeyLocation, Modifiers, Point};

#[path = "../../../tests/support/key.rs"]
mod key_events;
use key_events::press as key;

fn terminal_with(bytes: &[u8]) -> TerminalWidget {
    let mut widget = TerminalWidget::headless(20, 4);
    widget.feed(bytes);
    widget
}

fn clipboard_modifiers() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL | Modifiers::SHIFT
    }
}

fn letter_key(key: &str, unmodified: &str, modifiers: Modifiers) -> UiEvent {
    let event = KeyEvent {
        key_without_modifiers: unmodified.into(),
        code: format!("Key{}", unmodified.to_ascii_uppercase()),
        ..KeyEvent::logical(KeyPhase::Down, key, modifiers)
    };
    UiEvent::Key(event)
}

fn pixel_scroll(position: Point, delta_y: f64) -> UiEvent {
    UiEvent::scroll(
        position,
        [0., delta_y],
        plico_renderer::WheelDeltaMode::Pixel,
    )
}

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
    UiEvent::mouse(
        phase,
        Point { x, y },
        Some(PointerButton::Primary),
        buttons,
        modifiers,
    )
}

mod input_cases;
mod lifecycle_cases;
mod prompt_cases;
mod selection_cases;
