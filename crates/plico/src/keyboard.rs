//! Renderer-independent keyboard events and application shortcuts.
mod shortcut;
pub use shortcut::InvalidAccelerator;
bitflags::bitflags! {
    /// Keyboard modifiers active for an input event.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub struct Modifiers: u8 {
        /// Shift is held.
        const SHIFT = 1 << 0;
        /// Control is held.
        const CONTROL = 1 << 1;
        /// Alt/Option is held.
        const ALT = 1 << 2;
        /// Meta/Command/Windows is held.
        const META = 1 << 3;
    }
}

#[cfg(feature = "archive")]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
#[rkyv(remote = Modifiers)]
pub struct ModifierBits {
    #[rkyv(getter = Modifiers::bits)]
    bits: u8,
}

#[cfg(feature = "archive")]
impl From<ModifierBits> for Modifiers {
    fn from(value: ModifierBits) -> Self {
        Modifiers::from_bits_retain(value.bits)
    }
}

impl Modifiers {
    /// Command on macOS and Control elsewhere. This aliases a physical
    /// modifier without adding a new bit or changing its serialized name.
    pub const PRIMARY: Self = if cfg!(target_os = "macos") {
        Self::META
    } else {
        Self::CONTROL
    };

    /// Collect the four logical modifiers after the platform has resolved
    /// left/right keys and mapped Option / Command / Super.
    pub fn from_pressed(shift: bool, control: bool, alt: bool, meta: bool) -> Self {
        let mut modifiers = Self::empty();
        modifiers.set(Self::SHIFT, shift);
        modifiers.set(Self::CONTROL, control);
        modifiers.set(Self::ALT, alt);
        modifiers.set(Self::META, meta);
        modifiers
    }

    crate::field_getters! {
        const (self);
        /// Whether Shift is held.
        shift: bool => self.contains(Self::SHIFT),
        /// Whether Control is held.
        control: bool => self.contains(Self::CONTROL),
        /// Whether Alt/Option is held.
        alt: bool => self.contains(Self::ALT),
        /// Whether Meta/Command/Windows is held.
        meta: bool => self.contains(Self::META),
    }

    /// Platform primary shortcut modifier (Ctrl or Meta), excluding AltGr.
    pub const fn primary_shortcut(self) -> bool {
        const MASK: Modifiers = Modifiers::CONTROL
            .union(Modifiers::META)
            .union(Modifiers::ALT);
        self.intersection(MASK).bits() == Self::PRIMARY.bits()
    }
}

#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
/// Physical key transition phase.
pub enum KeyPhase {
    /// Key was pressed or auto-repeated.
    Down,
    /// Key was released.
    Up,
}

impl KeyPhase {
    /// Resolve an explicit pressed flag.
    pub const fn from_pressed(pressed: bool) -> Self {
        if pressed { Self::Down } else { Self::Up }
    }
}

#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
/// Physical location of a key with duplicated legends.
pub enum KeyLocation {
    #[default]
    /// Main section or a key without a meaningful side.
    Standard,
    /// Left-hand instance of a modifier key.
    Left,
    /// Right-hand instance of a modifier key.
    Right,
    /// Numeric keypad.
    Numpad,
}

impl KeyLocation {
    /// Return the DOM-compatible numeric `location` value.
    pub const fn dom_code(self) -> u8 {
        match self {
            Self::Standard => 0,
            Self::Left => 1,
            Self::Right => 2,
            Self::Numpad => 3,
        }
    }
}

#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
/// Keyboard event retaining both logical and physical-key information.
pub struct KeyEvent {
    /// Press/release phase.
    pub phase: KeyPhase,
    /// Logical key after applying active modifiers.
    pub key: String,
    /// Logical key with shortcut modifiers removed.
    pub key_without_modifiers: String,
    /// Physical-key code suitable for shortcut identity.
    pub code: String,
    /// Text the key would commit under normal text-input handling.
    pub text: Option<String>,
    /// Text produced when all modifiers are included.
    pub text_with_all_modifiers: Option<String>,
    /// Physical section containing the key.
    pub location: KeyLocation,
    /// Active keyboard modifiers.
    #[cfg_attr(feature = "archive", rkyv(with = ModifierBits))]
    pub modifiers: Modifiers,
    /// Whether this is an automatic repeat rather than the initial press.
    pub repeat: bool,
    /// Whether the platform synthesized this transition during focus recovery.
    pub synthetic: bool,
}

/// Editing shortcuts whose physical bindings follow platform conventions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StandardShortcut {
    /// Copy the current selection.
    Copy,
    /// Cut the current selection.
    Cut,
    /// Paste clipboard contents.
    Paste,
    /// Select all editable/selectable content.
    SelectAll,
    /// Reverse the last editing step.
    Undo,
    /// Reapply the last reversed editing step.
    Redo,
}

impl KeyEvent {
    /// Non-printing editing and navigation keys whose logical and physical
    /// names coincide. Function, modifier and media keys are handled by the consumer.
    pub const EDITING_KEYS: &[&str] = &[
        "Enter",
        "Tab",
        "Escape",
        "Backspace",
        "Delete",
        "Insert",
        "Home",
        "End",
        "PageUp",
        "PageDown",
        "ArrowLeft",
        "ArrowRight",
        "ArrowUp",
        "ArrowDown",
    ];

    /// A key down (including an auto-repeat) with no modifiers held.
    pub fn is_plain_press(&self) -> bool {
        self.phase == KeyPhase::Down && self.modifiers.is_empty()
    }

    /// Enter and both spellings of the space key activate standard controls.
    pub fn is_activation_key(&self) -> bool {
        matches!(self.key.as_str(), "Enter" | " " | "Space")
    }

    /// A single, non-control Unicode scalar from the logical key. This ignores
    /// modifiers and does not turn named keys or IME commits into characters.
    pub fn character(&self) -> Option<char> {
        self.key.parse::<char>().ok().filter(|ch| !ch.is_control())
    }

    /// Supply the physical code without changing the logical key or layout.
    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.code = code.into();
        self
    }

    /// Construct a logical key transition without committed text or a physical
    /// code. Recipe runners, synthetic navigation buttons and test hosts use
    /// this so they share the same defaults instead of hand-building events.
    pub fn logical(phase: KeyPhase, key: impl Into<String>, modifiers: Modifiers) -> Self {
        let key = key.into();
        Self {
            phase,
            key_without_modifiers: key.clone(),
            key,
            code: String::new(),
            text: None,
            text_with_all_modifiers: None,
            location: KeyLocation::Standard,
            modifiers,
            repeat: false,
            synthetic: false,
        }
    }

    /// Match a platform-standard editing shortcut. Physical combinations such
    /// as terminal Control+C should continue to inspect `modifiers` directly.
    pub fn matches_standard_shortcut(&self, shortcut: StandardShortcut) -> bool {
        if self.phase != KeyPhase::Down || !self.modifiers.primary_shortcut() {
            return false;
        }
        let matches = |key: &str| {
            self.key_without_modifiers.eq_ignore_ascii_case(key)
                || self.key.eq_ignore_ascii_case(key)
        };
        let shift = self.modifiers.shift();
        let key = match shortcut {
            StandardShortcut::Copy => "c",
            StandardShortcut::Cut => "x",
            StandardShortcut::Paste => "v",
            StandardShortcut::SelectAll => "a",
            StandardShortcut::Undo => "z",
            StandardShortcut::Redo => return (shift && matches("z")) || matches("y"),
        };
        !shift && matches(key)
    }
}

/// One logical-key or physical-code binding. Extra modifiers must match exactly.
/// Repeats are ignored unless explicitly enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    key: &'static str,
    modifiers: Modifiers,
    physical: bool,
    repeat: bool,
}
impl Shortcut {
    /// Bind a logical key (for example `"k"` or `"F5"`).
    pub const fn new(key: &'static str, modifiers: Modifiers) -> Self {
        Self {
            key,
            modifiers,
            physical: false,
            repeat: false,
        }
    }
    /// Bind Command on macOS and Control elsewhere.
    pub const fn primary(key: &'static str) -> Self {
        Self::new(key, Modifiers::PRIMARY)
    }
    /// Match a physical keyboard code (for example `"KeyK"`).
    pub const fn physical(code: &'static str, modifiers: Modifiers) -> Self {
        Self {
            physical: true,
            ..Self::new(code, modifiers)
        }
    }
    /// Also require Shift.
    pub const fn shift(mut self) -> Self {
        self.modifiers = self.modifiers.union(Modifiers::SHIFT);
        self
    }
    /// Allow OS key-repeat events, for actions such as navigation.
    pub const fn repeating(mut self) -> Self {
        self.repeat = true;
        self
    }
    /// Format this binding as it appears beside a desktop menu command.
    pub fn label(self) -> String {
        let key = if self.physical {
            self.key
                .strip_prefix("Key")
                .or_else(|| self.key.strip_prefix("Digit"))
                .filter(|key| key.len() == 1)
                .unwrap_or(self.key)
        } else {
            self.key
        };
        let mac = cfg!(target_os = "macos");
        let mut label = String::new();
        let modifiers = if mac {
            [
                (Modifiers::CONTROL, "⌃"),
                (Modifiers::ALT, "⌥"),
                (Modifiers::SHIFT, "⇧"),
                (Modifiers::META, "⌘"),
            ]
        } else {
            [
                (
                    Modifiers::META,
                    if cfg!(target_os = "windows") {
                        "Win"
                    } else {
                        "Super"
                    },
                ),
                (Modifiers::CONTROL, "Ctrl"),
                (Modifiers::ALT, "Alt"),
                (Modifiers::SHIFT, "Shift"),
            ]
        };
        for (modifier, name) in modifiers {
            if self.modifiers.contains(modifier) {
                label.push_str(name);
                if !mac {
                    label.push('+');
                }
            }
        }
        let key = match (mac, key) {
            (true, "Enter") => "↩",
            (true, "Escape") => "⎋",
            (true, "Backspace") => "⌫",
            (true, "Delete") => "⌦",
            (true, "Tab") => "⇥",
            (true, "ArrowLeft") => "←",
            (true, "ArrowRight") => "→",
            (true, "ArrowUp") => "↑",
            (true, "ArrowDown") => "↓",
            (_, "ArrowLeft") => "Left",
            (_, "ArrowRight") => "Right",
            (_, "ArrowUp") => "Up",
            (_, "ArrowDown") => "Down",
            (_, " " | "Space") => "Space",
            (_, key) => key,
        };
        if key.len() == 1 {
            label.push(char::from(key.as_bytes()[0].to_ascii_uppercase()));
        } else {
            label.push_str(key);
        }
        label
    }
    /// Match initial presses; never match synthetic focus-recovery events.
    pub fn matches(self, event: &KeyEvent) -> bool {
        let key = if self.physical {
            &event.code
        } else if !event.key_without_modifiers.is_empty()
            && event.key_without_modifiers != "Unidentified"
        {
            &event.key_without_modifiers
        } else {
            &event.key
        };
        event.phase == KeyPhase::Down
            && !event.synthetic
            && (!event.repeat || self.repeat)
            && event.modifiers == self.modifiers
            && self.key.eq_ignore_ascii_case(key)
    }
}

impl From<Shortcut> for crate::MenuShortcut {
    fn from(shortcut: Shortcut) -> Self {
        Self {
            label: shortcut.label(),
            key: (!shortcut.physical).then(|| shortcut.key.to_owned()),
            control: shortcut.modifiers.control(),
            alt: shortcut.modifiers.alt(),
            shift: shortcut.modifiers.shift(),
            meta: shortcut.modifiers.meta(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn event() -> KeyEvent {
        let mut event = KeyEvent::logical(KeyPhase::Down, "K", Shortcut::primary("k").modifiers);
        event.key_without_modifiers = "k".into();
        event.code = "KeyK".into();
        event
    }
    #[test]
    fn logical_events_have_backend_neutral_defaults() {
        let event = KeyEvent::logical(KeyPhase::Up, "BrowserBack", Modifiers::ALT);
        assert_eq!(event.key, "BrowserBack");
        assert_eq!(event.key_without_modifiers, "BrowserBack");
        assert!(event.code.is_empty());
        assert_eq!(event.location, KeyLocation::Standard);
        assert_eq!(event.modifiers, Modifiers::ALT);
        assert!(!event.repeat && !event.synthetic);
        assert!(event.text.is_none() && event.text_with_all_modifiers.is_none());
    }
    #[cfg(feature = "archive")]
    #[test]
    fn archived_key_preserves_physical_and_logical_fields() {
        let original = KeyEvent {
            phase: KeyPhase::Up,
            key: ",".into(),
            key_without_modifiers: ".".into(),
            code: "NumpadDecimal".into(),
            text: Some(",".into()),
            text_with_all_modifiers: None,
            location: KeyLocation::Numpad,
            modifiers: Modifiers::ALT | Modifiers::SHIFT,
            repeat: true,
            synthetic: true,
        };
        let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&original).unwrap();
        assert_eq!(
            rkyv::from_bytes::<KeyEvent, rkyv::rancor::Error>(&bytes).unwrap(),
            original
        );
    }
    #[test]
    fn exact_modifiers_physical_keys_repeat_and_recovery() {
        let mut key = event();
        let binding = Shortcut::primary("k");
        assert!(binding.matches(&key));
        key.modifiers |= Modifiers::SHIFT;
        assert!(!binding.matches(&key));
        assert!(binding.shift().matches(&key));
        key.repeat = true;
        assert!(!binding.shift().matches(&key));
        assert!(binding.shift().repeating().matches(&key));
        key.synthetic = true;
        assert!(!binding.shift().repeating().matches(&key));
        key = event();
        key.key = "different layout".into();
        key.key_without_modifiers = "other".into();
        assert!(!binding.matches(&key));
        assert!(Shortcut::physical("KeyK", key.modifiers).matches(&key));
        key.phase = KeyPhase::Up;
        assert!(!Shortcut::physical("KeyK", key.modifiers).matches(&key));
    }
}
