//! Crossterm to Plico keyboard event conversion.
use ::crossterm::event::{KeyCode, KeyEvent as ConsoleKey, KeyEventKind, KeyModifiers};
use plico::{KeyEvent, KeyPhase, Modifiers};
use std::borrow::Cow;

/// Convert a terminal key to Plico logical key names, without inventing a physical key code.
pub fn key_event(event: ConsoleKey) -> Option<KeyEvent> {
    let mut modifiers = Modifiers::empty();
    modifiers.set(
        Modifiers::SHIFT,
        event.modifiers.contains(KeyModifiers::SHIFT) || event.code == KeyCode::BackTab,
    );
    modifiers.set(
        Modifiers::CONTROL,
        event.modifiers.contains(KeyModifiers::CONTROL),
    );
    modifiers.set(Modifiers::ALT, event.modifiers.contains(KeyModifiers::ALT));
    modifiers.set(
        Modifiers::META,
        event
            .modifiers
            .intersects(KeyModifiers::SUPER | KeyModifiers::META),
    );

    let name = match event.code {
        KeyCode::Backspace => Cow::Borrowed("Backspace"),
        KeyCode::Enter => Cow::Borrowed("Enter"),
        KeyCode::Left => Cow::Borrowed("ArrowLeft"),
        KeyCode::Right => Cow::Borrowed("ArrowRight"),
        KeyCode::Up => Cow::Borrowed("ArrowUp"),
        KeyCode::Down => Cow::Borrowed("ArrowDown"),
        KeyCode::Home => Cow::Borrowed("Home"),
        KeyCode::End => Cow::Borrowed("End"),
        KeyCode::PageUp => Cow::Borrowed("PageUp"),
        KeyCode::PageDown => Cow::Borrowed("PageDown"),
        KeyCode::Tab | KeyCode::BackTab => Cow::Borrowed("Tab"),
        KeyCode::Delete => Cow::Borrowed("Delete"),
        KeyCode::Insert => Cow::Borrowed("Insert"),
        KeyCode::Esc => Cow::Borrowed("Escape"),
        KeyCode::Char(c) => Cow::Owned(c.to_string()),
        KeyCode::F(n) => Cow::Owned(format!("F{n}")),
        _ => return None,
    };
    let phase = if event.kind == KeyEventKind::Release {
        KeyPhase::Up
    } else {
        KeyPhase::Down
    };
    let mut key = KeyEvent::logical(phase, name, modifiers);
    if let KeyCode::Char(c) = event.code
        && phase == KeyPhase::Down
        && !c.is_control()
        && !modifiers.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META)
    {
        key.text = Some(key.key.clone());
        key.text_with_all_modifiers = key.text.clone();
    }
    key.repeat = event.kind == KeyEventKind::Repeat;
    Some(key)
}
