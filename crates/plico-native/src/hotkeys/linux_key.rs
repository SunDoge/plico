// Copyright 2022-2022 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0 OR MIT
//
// Adapted from global-hotkey 0.9.0, upstream b4185ab2f37b62e4d1bd2b8410fcf93e338f55fc.

//! The portal wants XKB names and X11 wants their numeric keysyms.
//! Keep the shared subset explicit so X11-only keys stay out of portal requests.
use global_hotkey::hotkey::Code;
use xkeysym::{RawKeysym, key};

macro_rules! symbols {
    (
        same: $($same:ident),*;
        digits: $($digit:ident => $n:literal),*;
        names: $($code:ident => $name:ident),* $(,)?
    ) => {
        pub(super) fn symbol(code: Code) -> Option<(RawKeysym, &'static str)> {
            Some(match code {
                $(Code::$same => (key::$same, stringify!($same)),)*
                $(Code::$digit => (key::_0 + $n, stringify!($n)),)*
                $(Code::$code => (key::$name, stringify!($name)),)*
                _ => return None,
            })
        }
    };
}

symbols! {
    same: Escape, Tab, Delete, Home, End,
        F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
        F13, F14, F15, F16, F17, F18, F19, F20, F21, F22, F23, F24,
        F25, F26, F27, F28, F29, F30, F31, F32, F33, F34, F35;
    digits: Digit0 => 0, Digit1 => 1, Digit2 => 2, Digit3 => 3, Digit4 => 4,
        Digit5 => 5, Digit6 => 6, Digit7 => 7, Digit8 => 8, Digit9 => 9;
    names:
        KeyA => A, KeyB => B, KeyC => C, KeyD => D, KeyE => E, KeyF => F,
        KeyG => G, KeyH => H, KeyI => I, KeyJ => J, KeyK => K, KeyL => L,
        KeyM => M, KeyN => N, KeyO => O, KeyP => P, KeyQ => Q, KeyR => R,
        KeyS => S, KeyT => T, KeyU => U, KeyV => V, KeyW => W, KeyX => X,
        KeyY => Y, KeyZ => Z,
        Space => space, Enter => Return, Backspace => BackSpace,
        ArrowUp => Up, ArrowDown => Down, ArrowLeft => Left, ArrowRight => Right,
        PageUp => Prior, PageDown => Next,
}
