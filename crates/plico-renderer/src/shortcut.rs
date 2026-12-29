//! Platform-aware shortcut matching layered over raw keyboard input.

#![warn(missing_docs)]

pub use crate::platform::StandardShortcut;

#[cfg(test)]
mod tests {
    use super::StandardShortcut;
    use crate::{KeyEvent, KeyPhase, Modifiers};

    #[test]
    fn standard_shortcuts_use_the_platform_primary_modifier() {
        let primary = Modifiers::PRIMARY;
        let event = KeyEvent {
            key_without_modifiers: "c".into(),
            code: "KeyC".into(),
            ..KeyEvent::logical(KeyPhase::Down, "C", primary)
        };

        assert!(event.matches_standard_shortcut(StandardShortcut::Copy));
        assert!(!event.matches_standard_shortcut(StandardShortcut::Paste));

        let mut shifted = event;
        shifted.modifiers |= Modifiers::SHIFT;
        assert!(!shifted.matches_standard_shortcut(StandardShortcut::Copy));
    }

    #[test]
    fn standard_shortcuts_use_the_key_without_modifiers() {
        let primary = Modifiers::PRIMARY;
        let event = KeyEvent {
            key_without_modifiers: "v".into(),
            code: "KeyV".into(),
            // Some platform/layout combinations do not expose the printable
            // logical key while Control or Command is held.
            ..KeyEvent::logical(KeyPhase::Down, "Unidentified", primary)
        };

        assert!(event.matches_standard_shortcut(StandardShortcut::Paste));
    }
}
