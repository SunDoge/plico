use plico_renderer::{KeyEvent, KeyPhase, Modifiers, UiEvent};

pub fn press(name: &str, modifiers: Modifiers) -> UiEvent {
    let mut event = KeyEvent::logical(KeyPhase::Down, name, modifiers);
    event.code = name.into();
    UiEvent::Key(event)
}
