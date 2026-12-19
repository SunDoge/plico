//! Normalize physical keys to evdev codes. Keep shortcuts independent
//! of the active XKB group and the logical character.
use plico::KeyLocation;
pub fn physical(raw: u32) -> (String, KeyLocation) {
    let code = match raw {
        1 => "Escape",
        2..=11 => return (format!("Digit{}", (raw - 1) % 10), KeyLocation::Standard),
        12 => "Minus",
        13 => "Equal",
        14 => "Backspace",
        15 => "Tab",
        16..=25 | 30..=38 | 44..=50 => {
            let c = match raw {
                16..=25 => b"QWERTYUIOP"[(raw - 16) as usize],
                30..=38 => b"ASDFGHJKL"[(raw - 30) as usize],
                _ => b"ZXCVBNM"[(raw - 44) as usize],
            };
            return (format!("Key{}", char::from(c)), KeyLocation::Standard);
        }
        26 => "BracketLeft",
        27 => "BracketRight",
        28 => "Enter",
        29 => "ControlLeft",
        39 => "Semicolon",
        40 => "Quote",
        41 => "Backquote",
        42 => "ShiftLeft",
        43 => "Backslash",
        51 => "Comma",
        52 => "Period",
        53 => "Slash",
        54 => "ShiftRight",
        55 => "NumpadMultiply",
        56 => "AltLeft",
        57 => "Space",
        58 => "CapsLock",
        59..=68 => return (format!("F{}", raw - 58), KeyLocation::Standard),
        69 => "NumLock",
        70 => "ScrollLock",
        71..=83 => [
            "Numpad7",
            "Numpad8",
            "Numpad9",
            "NumpadSubtract",
            "Numpad4",
            "Numpad5",
            "Numpad6",
            "NumpadAdd",
            "Numpad1",
            "Numpad2",
            "Numpad3",
            "Numpad0",
            "NumpadDecimal",
        ][(raw - 71) as usize],
        86 => "IntlBackslash",
        87 => "F11",
        88 => "F12",
        89 => "IntlRo",
        92 => "Convert",
        94 => "NonConvert",
        96 => "NumpadEnter",
        97 => "ControlRight",
        98 => "NumpadDivide",
        99 => "PrintScreen",
        100 => "AltRight",
        102 => "Home",
        103 => "ArrowUp",
        104 => "PageUp",
        105 => "ArrowLeft",
        106 => "ArrowRight",
        107 => "End",
        108 => "ArrowDown",
        109 => "PageDown",
        110 => "Insert",
        111 => "Delete",
        113 => "AudioVolumeMute",
        114 => "AudioVolumeDown",
        115 => "AudioVolumeUp",
        117 => "NumpadEqual",
        119 => "Pause",
        121 => "NumpadComma",
        122 => "Lang1",
        123 => "Lang2",
        124 => "IntlYen",
        125 => "SuperLeft",
        126 => "SuperRight",
        127 => "ContextMenu",
        158 => "BrowserBack",
        159 => "BrowserForward",
        163 => "MediaTrackNext",
        164 => "MediaPlayPause",
        165 => "MediaTrackPrevious",
        166 => "MediaStop",
        183..=194 => return (format!("F{}", raw - 170), KeyLocation::Standard),
        _ => {
            return (
                format!("Unidentified(Xkb({}))", raw.saturating_add(8)),
                KeyLocation::Standard,
            );
        }
    };
    let where_ = match raw {
        29 | 42 | 56 | 125 => KeyLocation::Left,
        54 | 97 | 100 | 126 => KeyLocation::Right,
        55 | 69 | 71..=83 | 96 | 98 | 117 | 121 => KeyLocation::Numpad,
        _ => KeyLocation::Standard,
    };
    (code.into(), where_)
}
#[test]
fn physical_code_and_location() {
    assert_eq!(physical(30), ("KeyA".into(), KeyLocation::Standard));
    assert_eq!(physical(96), ("NumpadEnter".into(), KeyLocation::Numpad));
    assert_eq!(physical(100).1, KeyLocation::Right);
    assert_eq!(physical(11).0, "Digit0");
}

#[cfg(target_os = "linux")]
use xkeysym::Keysym;
#[cfg(target_os = "linux")]
pub fn key_name(sym: Keysym) -> String {
    match sym {
        Keysym::Control_L | Keysym::Control_R => "Control",
        Keysym::Alt_L | Keysym::Alt_R => "Alt",
        Keysym::Shift_L | Keysym::Shift_R => "Shift",
        Keysym::Super_L | Keysym::Super_R => "Super",
        Keysym::ISO_Left_Tab | Keysym::Tab => "Tab",
        Keysym::Return | Keysym::KP_Enter => "Enter",
        Keysym::BackSpace => "Backspace",
        Keysym::Left => "ArrowLeft",
        Keysym::Right => "ArrowRight",
        Keysym::Up => "ArrowUp",
        Keysym::Down => "ArrowDown",
        Keysym::Page_Up => "PageUp",
        Keysym::Page_Down => "PageDown",
        _ => {
            if let Some(c) = sym.key_char().filter(|c| !c.is_control()) {
                return c.to_string();
            }
            sym.name()
                .unwrap_or("Unidentified")
                .trim_start_matches("XK_")
        }
    }
    .into()
}
