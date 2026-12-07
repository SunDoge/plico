use plico::{KeyEvent, KeyPhase, Modifiers, ViewInput};
use std::collections::HashSet;

/// Player input as observed by one fixed update. Keys use physical code
/// names such as `KeyW`, `Space` and `ArrowLeft`.
#[derive(Default)]
pub struct Input {
    down: HashSet<String>,
    pressed: HashSet<String>,
    released: HashSet<String>,
    point: [f32; 2],
    inside: bool,
    buttons: [bool; 3],
    b_pressed: [bool; 3],
    b_released: [bool; 3],
    wheel: [f32; 2],
    pub(crate) size: [f32; 2],
    focused: bool,
}

impl Input {
    /// Whether the physical key is currently held.
    pub fn down(&self, key: &str) -> bool {
        self.down.contains(key)
    }
    /// Whether the key was newly pressed since the preceding step.
    pub fn pressed(&self, key: &str) -> bool {
        self.pressed.contains(key)
    }
    /// Whether the key was released since the preceding step.
    pub fn released(&self, key: &str) -> bool {
        self.released.contains(key)
    }
    /// Local position and whether the pointer is over the view.
    pub fn pointer(&self) -> ([f32; 2], bool) {
        (self.point, self.inside)
    }
    /// Buttons are numbered primary (0), secondary (1), middle (2).
    pub fn pointer_down(&self, b: usize) -> bool {
        self.buttons.get(b) == Some(&true)
    }
    /// Button press accumulated since the previous step.
    pub fn pointer_pressed(&self, b: usize) -> bool {
        self.b_pressed.get(b) == Some(&true)
    }
    /// Button release accumulated since the previous step.
    pub fn pointer_released(&self, b: usize) -> bool {
        self.b_released.get(b) == Some(&true)
    }
    /// Summed wheel deltas in local DIPs, positive right/down.
    pub fn wheel(&self) -> [f32; 2] {
        self.wheel
    }
    /// Current viewport size in logical pixels.
    pub fn size(&self) -> [f32; 2] {
        self.size
    }
    /// Whether this view has keyboard focus.
    pub fn focused(&self) -> bool {
        self.focused
    }

    pub fn step(&mut self) {
        self.pressed.clear();
        self.released.clear();
        self.b_pressed = [false; 3];
        self.b_released = [false; 3];
        self.wheel = [0.; 2];
    }
    fn release_buttons(&mut self) {
        for i in 0..3 {
            self.b_released[i] |= self.buttons[i];
        }
        self.buttons = [false; 3];
    }
    pub fn set_size(&mut self, size: [f32; 2]) {
        self.size = size;
    }
    pub fn focus(&mut self, focused: bool) {
        if !focused {
            self.released.extend(self.down.drain());
            self.release_buttons();
        }
        self.focused = focused;
    }
    pub fn handle(&mut self, event: ViewInput) -> bool {
        match event {
            ViewInput::Key(key) => {
                if key.phase == KeyPhase::Down
                    && key
                        .modifiers
                        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META)
                {
                    return false;
                }
                let Some(code) = physical(&key) else {
                    return false;
                };
                if key.phase == KeyPhase::Down {
                    if self.down.insert(code.clone()) && !key.repeat {
                        self.pressed.insert(code);
                    }
                } else if self.down.remove(&code) {
                    self.released.insert(code);
                }
            }
            ViewInput::PointerButton {
                point,
                button,
                down,
            } => {
                self.point = point;
                if let Some(b) = button.filter(|&b| b < 3) {
                    if self.buttons[b] != down {
                        if down {
                            self.b_pressed[b] = true;
                        } else {
                            self.b_released[b] = true;
                        }
                    }
                    self.buttons[b] = down;
                }
            }
            ViewInput::PointerMove { point, over } => {
                self.point = point;
                self.inside = over;
            }
            ViewInput::Wheel([x, y]) => {
                self.wheel[0] += x;
                self.wheel[1] += y;
            }
            ViewInput::PointerCancel => self.release_buttons(),
            ViewInput::Blur => self.focus(false),
        }
        true
    }
}

fn physical(event: &KeyEvent) -> Option<String> {
    known(&event.code)
        .or_else(|| known(&event.key_without_modifiers))
        .or_else(|| known(&event.key))
}

// Key positions match the named keys in MyGO ui/keys.go. Unknown positions
// fall back to the logical key; unnamed and modifier-only keys bubble.
fn known(name: &str) -> Option<String> {
    if name.len() == 1 {
        let byte = name.as_bytes()[0];
        if byte.is_ascii_alphabetic() {
            return Some(format!("Key{}", char::from(byte.to_ascii_uppercase())));
        }
        if byte.is_ascii_digit() {
            return Some(format!("Digit{}", char::from(byte)));
        }
        let named = match byte {
            b' ' => "Space",
            b'-' => "Minus",
            b'=' => "Equal",
            b',' => "Comma",
            b'.' => "Period",
            b'/' => "Slash",
            b';' => "Semicolon",
            b'\'' => "Quote",
            b'[' => "BracketLeft",
            b']' => "BracketRight",
            b'\\' => "Backslash",
            b'`' => "Backquote",
            _ => return None,
        };
        return Some(named.into());
    }
    let physical_letter = name
        .strip_prefix("Key")
        .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_uppercase());
    let digit = name
        .strip_prefix("Digit")
        .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit());
    let function = name
        .strip_prefix('F')
        .and_then(|s| s.parse::<u8>().ok())
        .is_some_and(|n| (1..=12).contains(&n));
    (physical_letter
        || digit
        || function
        || matches!(
            name,
            "Enter"
                | "Escape"
                | "Backspace"
                | "Tab"
                | "Space"
                | "Delete"
                | "Insert"
                | "Home"
                | "End"
                | "PageUp"
                | "PageDown"
                | "ArrowLeft"
                | "ArrowRight"
                | "ArrowUp"
                | "ArrowDown"
                | "Minus"
                | "Equal"
                | "Comma"
                | "Period"
                | "Slash"
                | "Semicolon"
                | "Quote"
                | "BracketLeft"
                | "BracketRight"
                | "Backslash"
                | "Backquote"
                | "ContextMenu"
                | "BrowserBack"
                | "BrowserForward"
        ))
    .then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(phase: KeyPhase, code: &str, key: &str, mods: Modifiers, repeat: bool) -> ViewInput {
        let mut e = KeyEvent::logical(phase, key, mods);
        e.code = code.into();
        e.repeat = repeat;
        ViewInput::Key(e)
    }
    #[test]
    fn physical_before_logical_repeat_release_and_shortcut_fallthrough() {
        let mut i = Input::default();
        let plain = Modifiers::empty();
        assert!(i.handle(key(KeyPhase::Down, "KeyW", "z", plain, false)));
        assert!(i.down("KeyW") && i.pressed("KeyW") && !i.down("KeyZ"));
        i.step();
        assert!(i.handle(key(KeyPhase::Down, "KeyW", "z", plain, true)));
        assert!(!i.pressed("KeyW"));
        assert!(!i.handle(key(KeyPhase::Down, "KeyW", "z", Modifiers::CONTROL, false)));
        assert!(i.handle(key(KeyPhase::Up, "KeyW", "z", Modifiers::CONTROL, false)));
        assert!(i.released("KeyW") && !i.down("KeyW"));
        assert!(!i.handle(key(KeyPhase::Up, "ShiftLeft", "Shift", plain, false)));
        assert!(!i.handle(key(KeyPhase::Down, "F15", "Unidentified", plain, false)));
        assert!(i.handle(key(KeyPhase::Down, "Unidentified", "a", plain, false)));
        assert!(i.down("KeyA"));
    }
    #[test]
    fn pointer_edges_and_wheel_are_consumed_once_and_focus_loss_releases_holds() {
        let mut i = Input::default();
        i.focus(true);
        i.size = [120., 80.];
        i.handle(ViewInput::PointerMove {
            point: [25., 28.],
            over: true,
        });
        assert_eq!(i.pointer(), ([25., 28.], true));
        for b in 0..3 {
            i.handle(ViewInput::PointerButton {
                point: [12., 13.],
                button: Some(b),
                down: true,
            });
            assert!(i.pointer_pressed(b) && i.pointer_down(b));
        }
        i.handle(ViewInput::Wheel([2., 4.]));
        i.handle(ViewInput::Wheel([-1., 6.]));
        assert_eq!(i.wheel(), [1., 10.]);
        i.step();
        assert_eq!(i.wheel(), [0.; 2]);
        i.handle(key(KeyPhase::Down, "KeyW", "w", Modifiers::empty(), false));
        i.handle(ViewInput::Blur);
        assert!(!i.focused() && i.released("KeyW") && !i.down("KeyW"));
        for b in 0..3 {
            assert!(i.pointer_released(b) && !i.pointer_down(b) && !i.pointer_pressed(b));
        }
        assert!(!i.pointer_down(99));
        i.step();
        assert!(!i.pointer_released(1) && !i.released("KeyW"));
    }
}
