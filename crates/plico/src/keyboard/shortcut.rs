//! Recording and storage for logical accelerators. MyGO ui/shortcutrecorder.go @ 492277acc.
use super::{KeyEvent, KeyPhase, Modifiers, Shortcut};

const FUNCTIONS: &[&str] = &[
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
];
const NAMED: &[&str] = &[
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

fn key_name(name: &str) -> Option<&'static str> {
    const KEYS: &str = "abcdefghijklmnopqrstuvwxyz0123456789-=[]\\;',./`+ ";
    if name.len() == 1 {
        let i = KEYS.find(name.as_bytes()[0].to_ascii_lowercase() as char)?;
        return Some(&KEYS[i..i + 1]);
    }
    match name.to_ascii_lowercase().as_str() {
        "space" => Some(" "),
        "plus" => Some("+"),
        "left" => Some("ArrowLeft"),
        "right" => Some("ArrowRight"),
        "up" => Some("ArrowUp"),
        "down" => Some("ArrowDown"),
        _ => NAMED
            .iter()
            .chain(FUNCTIONS)
            .copied()
            .find(|k| k.eq_ignore_ascii_case(name)),
    }
}

impl Shortcut {
    /// Record a non-repeating logical press, leaving typing keys alone.
    pub fn record(event: &KeyEvent) -> Option<Self> {
        if event.phase != KeyPhase::Down || event.synthetic || event.repeat {
            return None;
        }
        let name = if matches!(event.key_without_modifiers.as_str(), "" | "Unidentified") {
            &event.key
        } else {
            &event.key_without_modifiers
        };
        let key = key_name(name)?;
        if (event.modifiers - Modifiers::SHIFT).is_empty() && !FUNCTIONS.contains(&key) {
            return None;
        }
        Some(Self::new(key, event.modifiers))
    }

    /// Stable accelerator for a recorded logical shortcut, independent of UI glyphs.
    pub fn accelerator(self) -> String {
        let mut out = String::new();
        for (flag, prefix) in [
            (Modifiers::META, "Super+"),
            (Modifiers::CONTROL, "Ctrl+"),
            (Modifiers::ALT, "Alt+"),
            (Modifiers::SHIFT, "Shift+"),
        ] {
            if self.modifiers.contains(flag) {
                out.push_str(prefix);
            }
        }
        out.push_str(match self.key {
            " " => "Space",
            "+" => "Plus",
            key => key,
        });
        out
    }
}

#[derive(Debug, snafu::Snafu)]
#[snafu(display("invalid keyboard accelerator"))]
pub struct InvalidAccelerator;

impl std::str::FromStr for Shortcut {
    type Err = InvalidAccelerator;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut parts = value.split('+').map(str::trim);
        let key =
            key_name(parts.next_back().ok_or(InvalidAccelerator)?).ok_or(InvalidAccelerator)?;
        let mut mods = Modifiers::empty();
        for part in parts {
            let flag = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => Modifiers::CONTROL,
                "alt" | "option" => Modifiers::ALT,
                "shift" => Modifiers::SHIFT,
                "meta" | "super" | "win" | "cmd" | "command" => Modifiers::META,
                "cmdorctrl" | "commandorcontrol" => Self::primary("").modifiers,
                _ => return Err(InvalidAccelerator),
            };
            if mods.contains(flag) {
                return Err(InvalidAccelerator);
            }
            mods |= flag;
        }
        Ok(Self::new(key, mods))
    }
}
