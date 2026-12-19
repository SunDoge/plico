use super::*;
use plico_renderer::{
    GesturePhase, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerEvent, PointerPhase,
    WHEEL_LINE_DELTA, WheelDeltaMode, WheelEvent, style::CursorStyle,
};
use std::cell::Cell;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Default)]
pub(super) struct Input {
    contacts: pointer::Contacts,
    buttons: Cell<u32>,
    inside: Cell<bool>,
    position: Cell<Point>,
    high: Cell<Option<u16>>,
    modifiers: Cell<Modifiers>,
    cursor: Cell<CursorStyle>,
    pub ime: ime::Composition,
}

fn cursor(style: CursorStyle) {
    let name = match style {
        CursorStyle::Default => IDC_ARROW,
        CursorStyle::Pointer | CursorStyle::Grab | CursorStyle::Grabbing => IDC_HAND,
        CursorStyle::Move => IDC_SIZEALL,
        CursorStyle::EwResize => IDC_SIZEWE,
        CursorStyle::NsResize => IDC_SIZENS,
        CursorStyle::Text => IDC_IBEAM,
        CursorStyle::Crosshair => IDC_CROSS,
        CursorStyle::NotAllowed => IDC_NO,
        CursorStyle::Wait => IDC_WAIT,
        CursorStyle::Hidden => null(),
    };
    // SAFETY: these are shared system cursors, never destroyed by the caller.
    unsafe {
        SetCursor(if name.is_null() {
            null_mut()
        } else {
            LoadCursorW(null_mut(), name)
        });
    }
}
impl Window {
    pub fn sync_input(&self, host: &mut dyn Host) {
        let i = &self.inbox.input;
        let style = host.native_pointer_cursor();
        if i.cursor.replace(style) != style && i.inside.get() {
            cursor(style);
        }
        i.ime.sync(
            self.hwnd(),
            self.metrics
                .focused
                .then(|| host.native_ime_state())
                .flatten(),
            self.metrics.scale_factor,
        );
    }
}
pub(super) fn point(lp: LPARAM) -> POINT {
    POINT {
        x: lp as i16 as i32,
        y: (lp >> 16) as i16 as i32,
    }
}
pub(super) fn modifiers() -> Modifiers {
    let pressed = |vk: u16| unsafe { GetKeyState(vk as i32) < 0 };
    let mut mods = Modifiers::empty();
    mods.set(Modifiers::CONTROL, pressed(VK_CONTROL));
    mods.set(Modifiers::SHIFT, pressed(VK_SHIFT));
    mods.set(Modifiers::ALT, pressed(VK_MENU));
    mods.set(Modifiers::META, pressed(VK_LWIN) || pressed(VK_RWIN));
    mods
}

// Set 1 non-extended scan codes share the PC evdev numbering. Map E0 keys
// before using the common physical-key table so numpad and right keys survive.
fn scan(lp: LPARAM) -> u32 {
    let code = (lp as u32 >> 16) & 255;
    if lp & (1 << 24) == 0 {
        return code;
    }
    match code {
        28 => 96,
        29 => 97,
        53 => 98,
        55 => 99,
        56 => 100,
        71 => 102,
        72 => 103,
        73 => 104,
        75 => 105,
        77 => 106,
        79 => 107,
        80 => 108,
        81 => 109,
        82 => 110,
        83 => 111,
        91 => 125,
        92 => 126,
        93 => 127,
        _ => 0,
    }
}
fn key(vk: u16, lp: LPARAM, down: bool, mods: Modifiers) -> KeyEvent {
    let (code, location) = plico_window::keycode::physical(scan(lp));
    let name = match vk {
        VK_RETURN => "Enter",
        VK_ESCAPE => "Escape",
        VK_TAB => "Tab",
        VK_BACK => "Backspace",
        VK_DELETE => "Delete",
        VK_LEFT => "ArrowLeft",
        VK_RIGHT => "ArrowRight",
        VK_UP => "ArrowUp",
        VK_DOWN => "ArrowDown",
        VK_HOME => "Home",
        VK_END => "End",
        VK_NEXT => "PageDown",
        VK_PRIOR => "PageUp",
        VK_INSERT => "Insert",
        VK_SHIFT => "Shift",
        VK_CONTROL => "Control",
        VK_MENU => "Alt",
        VK_LWIN | VK_RWIN => "Super",
        VK_SPACE => " ",
        _ => "",
    };
    let translate = |state: &[u8; 256]| {
        let mut out = [0u16; 8];
        // SAFETY: both buffers match Win32's lengths. Flag 4 leaves the
        // keyboard dead-key state to TranslateMessage and WM_CHAR.
        let n = unsafe {
            ToUnicode(
                vk.into(),
                (lp as u32 >> 16) & 255,
                state.as_ptr(),
                out.as_mut_ptr(),
                8,
                4,
            )
        };
        (n > 0)
            .then(|| String::from_utf16_lossy(&out[..n as usize]))
            .filter(|s| !s.chars().any(char::is_control))
    };
    let plain = if name.is_empty() {
        translate(&[0; 256]).unwrap_or_else(|| code.clone())
    } else {
        name.to_owned()
    };
    let mut state = [0u8; 256];
    unsafe {
        GetKeyboardState(state.as_mut_ptr());
    }
    let text = translate(&state);
    let mut e = KeyEvent::logical(
        if down { KeyPhase::Down } else { KeyPhase::Up },
        text.clone().unwrap_or_else(|| plain.clone()),
        mods,
    );
    e.key_without_modifiers = plain;
    e.code = code;
    e.location = location;
    e.repeat = down && lp & (1 << 30) != 0;
    if down {
        e.text = text.clone();
        e.text_with_all_modifiers = text;
    }
    e
}

pub(super) fn message(h: HWND, i: &Inbox, m: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let s = &i.input;
    let pointer = |phase, button| {
        i.push(UiEvent::Pointer(PointerEvent {
            phase,
            position: s.position.get(),
            button,
            buttons: s.buttons.get(),
            properties: Default::default(),
            modifiers: modifiers(),
        }));
    };
    // SAFETY: only invoked by the owner window procedure. Native calls can
    // re-enter it, so no queue borrow is held while calling user32.
    unsafe {
        match m {
            WM_POINTERDOWN
            | WM_POINTERUP
            | WM_POINTERUPDATE
            | WM_POINTERCAPTURECHANGED
            | WM_POINTERLEAVE => {
                return s.contacts.message(h, i, m, wp as u16 as u32).then_some(0);
            }
            WM_SETCURSOR if lp as u16 as u32 == HTCLIENT => {
                cursor(s.cursor.get());
                return Some(1);
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_LBUTTONUP
            | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP | WM_MOUSEWHEEL
            | WM_MOUSEHWHEEL => {
                let mut p = point(lp);
                let wheel = m == WM_MOUSEWHEEL || m == WM_MOUSEHWHEEL;
                if wheel {
                    ScreenToClient(h, &mut p);
                }
                let scale = GetDpiForWindow(h).max(1) as f64 / 96.;
                let position = Point {
                    x: p.x as f64 / scale,
                    y: p.y as f64 / scale,
                };
                s.position.set(position);
                if wheel {
                    let delta = (wp >> 16) as i16 as f64 / 120. * WHEEL_LINE_DELTA;
                    i.push(UiEvent::Wheel(WheelEvent {
                        position,
                        modifiers: modifiers(),
                        phase: GesturePhase::Changed,
                        delta_mode: WheelDeltaMode::Line,
                        delta_x: if m == WM_MOUSEHWHEEL { delta } else { 0. },
                        delta_y: if m == WM_MOUSEWHEEL { -delta } else { 0. },
                    }));
                } else if m == WM_MOUSEMOVE {
                    if !s.inside.replace(true) {
                        TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            dwHoverTime: 0,
                        });
                        pointer(PointerPhase::Enter, None);
                    }
                    pointer(PointerPhase::Move, None);
                } else {
                    let button = match m {
                        WM_LBUTTONDOWN | WM_LBUTTONUP => PointerButton::Primary,
                        WM_RBUTTONDOWN | WM_RBUTTONUP => PointerButton::Secondary,
                        WM_MBUTTONDOWN | WM_MBUTTONUP => PointerButton::Auxiliary,
                        _ => PointerButton::Other(2 + (wp >> 16) as u16),
                    };
                    if matches!(
                        m,
                        WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_RBUTTONDOWN | WM_XBUTTONDOWN
                    ) {
                        SetCapture(h);
                        s.buttons.set(s.buttons.get() | button.mask());
                        pointer(PointerPhase::Down, Some(button));
                    } else {
                        s.buttons.set(s.buttons.get() & !button.mask());
                        pointer(PointerPhase::Up, Some(button));
                        if s.buttons.get() == 0 && GetCapture() == h {
                            ReleaseCapture();
                        }
                    }
                }
                return Some(matches!(m, WM_XBUTTONDOWN | WM_XBUTTONUP) as isize);
            }
            0x02a3 => {
                // WM_MOUSELEAVE
                s.inside.set(false);
                pointer(PointerPhase::Leave, None);
            }
            WM_CAPTURECHANGED | WM_KILLFOCUS => {
                if m == WM_KILLFOCUS {
                    s.contacts.clear(i);
                }
                if s.buttons.replace(0) != 0 {
                    pointer(PointerPhase::Cancel, None);
                }
                if m == WM_KILLFOCUS {
                    s.high.set(None);
                    s.modifiers.set(Modifiers::empty());
                    i.push(UiEvent::ModifiersChanged(Modifiers::empty()));
                }
            }
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP => {
                let mods = modifiers();
                if s.modifiers.replace(mods) != mods {
                    i.push(UiEvent::ModifiersChanged(mods));
                }
                if wp as u16 != VK_PROCESSKEY {
                    i.push(UiEvent::Key(key(
                        wp as u16,
                        lp,
                        m == WM_KEYDOWN || m == WM_SYSKEYDOWN,
                        mods,
                    )));
                }
                if m == WM_KEYDOWN || m == WM_KEYUP {
                    return Some(0);
                }
            }
            WM_CHAR => {
                let unit = wp as u16;
                if (0xd800..=0xdbff).contains(&unit) {
                    s.high.set(Some(unit));
                } else {
                    let text: String = char::decode_utf16(s.high.take().into_iter().chain([unit]))
                        .flatten()
                        .filter(|c| !c.is_control())
                        .collect();
                    if !text.is_empty() {
                        i.push(UiEvent::TextInput(text));
                    }
                }
                return Some(0);
            }
            _ => return s.ime.message(h, i, m, wp, lp),
        }
    }
    None
}
