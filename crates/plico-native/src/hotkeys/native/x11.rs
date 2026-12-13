// Copyright 2022-2022 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Adapted from global-hotkey 0.9.0, upstream b4185ab2f37b62e4d1bd2b8410fcf93e338f55fc.

use super::deliver;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use std::{collections::BTreeMap, sync::mpsc, time::Duration};
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::xproto::{ConnectionExt, GrabMode, KeyButMask, Keycode, ModMask, Window};
use x11rb::protocol::{ErrorKind, Event, xkb};
use x11rb::rust_connection::RustConnection;
use xkeysym::RawKeysym;

enum Operation {
    Register,
    Unregister,
}

struct Request {
    operation: Operation,
    hotkey: HotKey,
    reply: mpsc::SyncSender<Result<(), String>>,
}

pub(super) struct Manager {
    commands: mpsc::Sender<Request>,
}

impl Manager {
    pub(super) fn new() -> Result<Self, String> {
        let (commands, receiver) = mpsc::channel();
        let (ready, started) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("plico-x11-hotkeys".into())
            .spawn(move || match connect() {
                Ok((connection, root)) => {
                    if ready.send(Ok(())).is_ok() {
                        process_events(connection, root, receiver);
                    }
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            })
            .map_err(|error| error.to_string())?;
        started.recv().map_err(|error| error.to_string())??;
        Ok(Self { commands })
    }

    pub(super) fn register(&self, hotkey: HotKey) -> Result<(), String> {
        self.request(Operation::Register, hotkey)
    }

    pub(super) fn unregister(&self, hotkey: HotKey) -> Result<(), String> {
        self.request(Operation::Unregister, hotkey)
    }

    fn request(&self, operation: Operation, hotkey: HotKey) -> Result<(), String> {
        let (reply, response) = mpsc::sync_channel(1);
        self.commands
            .send(Request {
                operation,
                hotkey,
                reply,
            })
            .map_err(|_| "X11 hotkey worker stopped".to_owned())?;
        response.recv().map_err(|error| error.to_string())?
    }
}

fn connect() -> Result<(RustConnection, Window), String> {
    let (connection, screen) = RustConnection::connect(None)
        .map_err(|error| format!("Unable to open X11 connection: {error}"))?;
    xkb::ConnectionExt::xkb_use_extension(&connection, 1, 0)
        .map_err(|error| error.to_string())?
        .reply()
        .map_err(|error| error.to_string())?;
    xkb::ConnectionExt::xkb_per_client_flags(
        &connection,
        xkb::ID::USE_CORE_KBD.into(),
        xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT,
        xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT,
        Default::default(),
        Default::default(),
        Default::default(),
    )
    .map_err(|error| error.to_string())?
    .reply()
    .map_err(|error| error.to_string())?;
    let root = connection.setup().roots[screen].root;
    Ok((connection, root))
}

fn process_events(connection: RustConnection, root: Window, receiver: mpsc::Receiver<Request>) {
    let mut hotkeys = BTreeMap::<Keycode, Vec<HotKeyState>>::new();
    let modifiers = KeyButMask::CONTROL | KeyButMask::SHIFT | KeyButMask::MOD4 | KeyButMask::MOD1;
    loop {
        loop {
            match connection.poll_for_event() {
                Ok(Some(Event::KeyPress(event))) => {
                    let mods = ModMask::from((event.state & modifiers).bits());
                    for key in hotkeys.get_mut(&event.detail).into_iter().flatten() {
                        if key.mods == mods && !key.pressed {
                            key.pressed = true;
                            deliver(key.id, true);
                        }
                    }
                }
                Ok(Some(Event::KeyRelease(event))) => {
                    for key in hotkeys.get_mut(&event.detail).into_iter().flatten() {
                        if key.pressed {
                            key.pressed = false;
                            deliver(key.id, false);
                        }
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => return,
            }
        }
        match receiver.recv_timeout(Duration::from_millis(50)) {
            Ok(Request {
                operation,
                hotkey,
                reply,
            }) => {
                let result = match operation {
                    Operation::Register => register_hotkey(&connection, root, &mut hotkeys, hotkey),
                    Operation::Unregister => {
                        unregister_hotkey(&connection, root, &mut hotkeys, hotkey)
                    }
                };
                let _ = reply.send(result);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

// XGrabKey works only with the exact state (modifiers)
// and since X11 considers NumLock, ScrollLock and CapsLock a modifier when it is ON,
// we also need to register our shortcut combined with these extra modifiers as well
fn ignored_mods() -> [ModMask; 4] {
    [
        ModMask::default(), // modifier only
        ModMask::M2,        // NumLock
        ModMask::LOCK,      // CapsLock
        ModMask::M2 | ModMask::LOCK,
    ]
}

fn register_hotkey(
    conn: &RustConnection,
    root: Window,
    hotkeys: &mut BTreeMap<Keycode, Vec<HotKeyState>>,
    hotkey: HotKey,
) -> Result<(), String> {
    let key = keycode_to_x11_keysym(hotkey.key)
        .ok_or_else(|| format!("Unknown scancode for key: {}", hotkey.key))?;
    let keycode = keysym_to_keycode(conn, key)?
        .ok_or_else(|| format!("Unable to find keycode for key: {}", hotkey.key))?;
    let mods = modifiers_to_x11_mods(hotkey.mods);
    let entry = hotkeys.entry(keycode).or_default();
    if entry.iter().any(|state| state.mods == mods) {
        return Err(format!("accelerator already registered: {hotkey}"));
    }

    let masks = ignored_mods().map(|ignored| mods | ignored);
    for (index, &mask) in masks.iter().enumerate() {
        let result = conn
            .grab_key(false, root, mask, keycode, GrabMode::ASYNC, GrabMode::ASYNC)
            .map_err(ReplyError::from)
            .and_then(|request| request.check());
        if let Err(error) = result {
            // Release only the grabs this registration acquired.
            for &grabbed in &masks[..index] {
                if let Ok(request) = conn.ungrab_key(keycode, root, grabbed) {
                    let _ = request.check();
                }
            }
            return Err(match error {
                ReplyError::X11Error(error) if error.error_kind == ErrorKind::Access => {
                    format!("accelerator already registered: {hotkey}")
                }
                error => error.to_string(),
            });
        }
    }
    entry.push(HotKeyState {
        id: hotkey.id(),
        mods,
        pressed: false,
    });
    Ok(())
}

fn unregister_hotkey(
    conn: &RustConnection,
    root: Window,
    hotkeys: &mut BTreeMap<Keycode, Vec<HotKeyState>>,
    hotkey: HotKey,
) -> Result<(), String> {
    let Some((keycode, entry)) = hotkeys
        .iter_mut()
        .find(|(_, entry)| entry.iter().any(|state| state.id == hotkey.id()))
    else {
        return Err(format!("accelerator is not registered: {hotkey}"));
    };
    let mods = modifiers_to_x11_mods(hotkey.mods);
    for ignored in ignored_mods() {
        conn.ungrab_key(*keycode, root, mods | ignored)
            .map_err(|error| error.to_string())?
            .check()
            .map_err(|error| error.to_string())?;
    }
    entry.retain(|state| state.id != hotkey.id());
    Ok(())
}

struct HotKeyState {
    id: u32,
    pressed: bool,
    mods: ModMask,
}

fn keycode_to_x11_keysym(key: Code) -> Option<RawKeysym> {
    Some(match key {
        Code::KeyA => xkeysym::key::A,
        Code::KeyB => xkeysym::key::B,
        Code::KeyC => xkeysym::key::C,
        Code::KeyD => xkeysym::key::D,
        Code::KeyE => xkeysym::key::E,
        Code::KeyF => xkeysym::key::F,
        Code::KeyG => xkeysym::key::G,
        Code::KeyH => xkeysym::key::H,
        Code::KeyI => xkeysym::key::I,
        Code::KeyJ => xkeysym::key::J,
        Code::KeyK => xkeysym::key::K,
        Code::KeyL => xkeysym::key::L,
        Code::KeyM => xkeysym::key::M,
        Code::KeyN => xkeysym::key::N,
        Code::KeyO => xkeysym::key::O,
        Code::KeyP => xkeysym::key::P,
        Code::KeyQ => xkeysym::key::Q,
        Code::KeyR => xkeysym::key::R,
        Code::KeyS => xkeysym::key::S,
        Code::KeyT => xkeysym::key::T,
        Code::KeyU => xkeysym::key::U,
        Code::KeyV => xkeysym::key::V,
        Code::KeyW => xkeysym::key::W,
        Code::KeyX => xkeysym::key::X,
        Code::KeyY => xkeysym::key::Y,
        Code::KeyZ => xkeysym::key::Z,
        Code::Backslash => xkeysym::key::backslash,
        Code::IntlBackslash => xkeysym::key::backslash,
        Code::IntlRo => xkeysym::key::kana_RO,
        Code::IntlYen => xkeysym::key::yen,
        Code::BracketLeft => xkeysym::key::bracketleft,
        Code::BracketRight => xkeysym::key::bracketright,
        Code::Backquote => xkeysym::key::quoteleft,
        Code::Comma => xkeysym::key::comma,
        Code::Digit0 => xkeysym::key::_0,
        Code::Digit1 => xkeysym::key::_1,
        Code::Digit2 => xkeysym::key::_2,
        Code::Digit3 => xkeysym::key::_3,
        Code::Digit4 => xkeysym::key::_4,
        Code::Digit5 => xkeysym::key::_5,
        Code::Digit6 => xkeysym::key::_6,
        Code::Digit7 => xkeysym::key::_7,
        Code::Digit8 => xkeysym::key::_8,
        Code::Digit9 => xkeysym::key::_9,
        Code::Equal => xkeysym::key::equal,
        Code::Minus => xkeysym::key::minus,
        Code::Period => xkeysym::key::period,
        Code::Quote => xkeysym::key::leftsinglequotemark,
        Code::Semicolon => xkeysym::key::semicolon,
        Code::Slash => xkeysym::key::slash,
        Code::Backspace => xkeysym::key::BackSpace,
        Code::CapsLock => xkeysym::key::Caps_Lock,
        Code::ContextMenu => xkeysym::key::Menu,
        Code::Enter => xkeysym::key::Return,
        Code::Space => xkeysym::key::space,
        Code::Tab => xkeysym::key::Tab,
        Code::Convert => xkeysym::key::Henkan,
        Code::KanaMode => xkeysym::key::Hiragana_Katakana,
        Code::Lang1 => xkeysym::key::Hangul,
        Code::Lang2 => xkeysym::key::Hangul_Hanja,
        Code::Lang3 => xkeysym::key::Katakana,
        Code::Lang4 => xkeysym::key::Hiragana,
        Code::Lang5 => xkeysym::key::Zenkaku_Hankaku,
        Code::NonConvert => xkeysym::key::Muhenkan,
        Code::Delete => xkeysym::key::Delete,
        Code::End => xkeysym::key::End,
        Code::Help => xkeysym::key::Help,
        Code::Home => xkeysym::key::Home,
        Code::Insert => xkeysym::key::Insert,
        Code::PageDown => xkeysym::key::Page_Down,
        Code::PageUp => xkeysym::key::Page_Up,
        Code::ArrowDown => xkeysym::key::Down,
        Code::ArrowLeft => xkeysym::key::Left,
        Code::ArrowRight => xkeysym::key::Right,
        Code::ArrowUp => xkeysym::key::Up,
        Code::Numpad0 => xkeysym::key::KP_0,
        Code::Numpad1 => xkeysym::key::KP_1,
        Code::Numpad2 => xkeysym::key::KP_2,
        Code::Numpad3 => xkeysym::key::KP_3,
        Code::Numpad4 => xkeysym::key::KP_4,
        Code::Numpad5 => xkeysym::key::KP_5,
        Code::Numpad6 => xkeysym::key::KP_6,
        Code::Numpad7 => xkeysym::key::KP_7,
        Code::Numpad8 => xkeysym::key::KP_8,
        Code::Numpad9 => xkeysym::key::KP_9,
        Code::NumpadAdd => xkeysym::key::KP_Add,
        Code::NumpadClear => xkeysym::key::KP_Begin,
        Code::NumpadComma => xkeysym::key::KP_Separator,
        Code::NumpadDecimal => xkeysym::key::KP_Decimal,
        Code::NumpadDivide => xkeysym::key::KP_Divide,
        Code::NumpadMultiply => xkeysym::key::KP_Multiply,
        Code::NumpadSubtract => xkeysym::key::KP_Subtract,
        Code::Escape => xkeysym::key::Escape,
        Code::PrintScreen => xkeysym::key::Print,
        Code::ScrollLock => xkeysym::key::Scroll_Lock,
        Code::NumLock => xkeysym::key::Num_Lock,
        Code::F1 => xkeysym::key::F1,
        Code::F2 => xkeysym::key::F2,
        Code::F3 => xkeysym::key::F3,
        Code::F4 => xkeysym::key::F4,
        Code::F5 => xkeysym::key::F5,
        Code::F6 => xkeysym::key::F6,
        Code::F7 => xkeysym::key::F7,
        Code::F8 => xkeysym::key::F8,
        Code::F9 => xkeysym::key::F9,
        Code::F10 => xkeysym::key::F10,
        Code::F11 => xkeysym::key::F11,
        Code::F12 => xkeysym::key::F12,
        Code::F13 => xkeysym::key::F13,
        Code::F14 => xkeysym::key::F14,
        Code::F15 => xkeysym::key::F15,
        Code::F16 => xkeysym::key::F16,
        Code::F17 => xkeysym::key::F17,
        Code::F18 => xkeysym::key::F18,
        Code::F19 => xkeysym::key::F19,
        Code::F20 => xkeysym::key::F20,
        Code::F21 => xkeysym::key::F21,
        Code::F22 => xkeysym::key::F22,
        Code::F23 => xkeysym::key::F23,
        Code::F24 => xkeysym::key::F24,
        Code::F25 => xkeysym::key::F25,
        Code::F26 => xkeysym::key::F26,
        Code::F27 => xkeysym::key::F27,
        Code::F28 => xkeysym::key::F28,
        Code::F29 => xkeysym::key::F29,
        Code::F30 => xkeysym::key::F30,
        Code::F31 => xkeysym::key::F31,
        Code::F32 => xkeysym::key::F32,
        Code::F33 => xkeysym::key::F33,
        Code::F34 => xkeysym::key::F34,
        Code::F35 => xkeysym::key::F35,
        Code::BrowserBack => xkeysym::key::XF86_Back,
        Code::BrowserFavorites => xkeysym::key::XF86_Favorites,
        Code::BrowserForward => xkeysym::key::XF86_Forward,
        Code::BrowserHome => xkeysym::key::XF86_HomePage,
        Code::BrowserRefresh => xkeysym::key::XF86_Refresh,
        Code::BrowserSearch => xkeysym::key::XF86_Search,
        Code::BrowserStop => xkeysym::key::XF86_Stop,
        Code::Eject => xkeysym::key::XF86_Eject,
        Code::LaunchApp1 => xkeysym::key::XF86_MyComputer,
        Code::LaunchApp2 => xkeysym::key::XF86_Calculator,
        Code::LaunchMail => xkeysym::key::XF86_Mail,
        Code::MediaSelect => xkeysym::key::XF86_AudioMedia,
        Code::Power => xkeysym::key::XF86_PowerOff,
        Code::Sleep => xkeysym::key::XF86_Sleep,
        Code::WakeUp => xkeysym::key::XF86_WakeUp,
        Code::Again => xkeysym::key::Redo,
        Code::Find => xkeysym::key::Find,
        Code::Undo => xkeysym::key::Undo,
        Code::Hiragana => xkeysym::key::Hiragana,
        Code::Katakana => xkeysym::key::Katakana,
        Code::AudioVolumeDown => xkeysym::key::XF86_AudioLowerVolume,
        Code::AudioVolumeMute => xkeysym::key::XF86_AudioMute,
        Code::AudioVolumeUp => xkeysym::key::XF86_AudioRaiseVolume,
        Code::MediaPlay => xkeysym::key::XF86_AudioPlay,
        Code::MediaPause => xkeysym::key::XF86_AudioPause,
        Code::MediaStop => xkeysym::key::XF86_AudioStop,
        Code::MediaTrackNext => xkeysym::key::XF86_AudioNext,
        Code::MediaTrackPrevious => xkeysym::key::XF86_AudioPrev,
        Code::Pause => xkeysym::key::Pause,
        _ => return None,
    })
}

fn modifiers_to_x11_mods(modifiers: Modifiers) -> ModMask {
    let mut x11mods = ModMask::default();
    if modifiers.contains(Modifiers::SHIFT) {
        x11mods |= ModMask::SHIFT;
    }
    #[allow(deprecated)]
    if modifiers.intersects(Modifiers::SUPER | Modifiers::META) {
        x11mods |= ModMask::M4;
    }
    if modifiers.contains(Modifiers::ALT) {
        x11mods |= ModMask::M1;
    }
    if modifiers.contains(Modifiers::CONTROL) {
        x11mods |= ModMask::CONTROL;
    }
    x11mods
}

fn keysym_to_keycode(conn: &RustConnection, keysym: RawKeysym) -> Result<Option<Keycode>, String> {
    let setup = conn.setup();
    let min_keycode = setup.min_keycode;
    let max_keycode = setup.max_keycode;
    let count = max_keycode - min_keycode + 1;

    let mapping = conn
        .get_keyboard_mapping(min_keycode, count)
        .map_err(|err| err.to_string())?
        .reply()
        .map_err(|err| err.to_string())?;

    let keysyms_per_keycode = mapping.keysyms_per_keycode as usize;

    for (i, keysyms) in mapping.keysyms.chunks(keysyms_per_keycode).enumerate() {
        if keysyms.contains(&keysym) {
            return Ok(Some(min_keycode + i as u8));
        }
    }

    Ok(None)
}
