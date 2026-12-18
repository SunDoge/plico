use super::{Devices, Sink, State, Windows};
use plico_renderer::{
    GesturePhase, KeyPhase, Modifiers, Point, PointerButton, PointerPhase, UiEvent, WheelDeltaMode,
    WheelEvent,
};
use smithay_client_toolkit::{
    compositor::SurfaceData,
    seat::{
        keyboard::{
            KeyEvent, KeyboardHandler, Keysym, Modifiers as XkbModifiers, RawModifiers, RepeatInfo,
        },
        pointer::{
            BTN_BACK, BTN_EXTRA, BTN_FORWARD, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, BTN_SIDE,
            CursorIcon, PointerData, PointerEvent, PointerEventKind, PointerHandler,
        },
    },
    shm::Shm,
};
use std::time::Instant;
use wayland_client::{
    Connection, Proxy, QueueHandle,
    protocol::{
        wl_keyboard::WlKeyboard, wl_pointer::WlPointer, wl_seat::WlSeat, wl_surface::WlSurface,
    },
};

type Queue = QueueHandle<State>;

// SCTK mouse icons and the tablet cursor-shape protocol share these names.
macro_rules! cursor_for {
    ($style:expr, $kind:ident) => {{
        use plico::CursorStyle::*;
        match $style {
            Hidden => None,
            Default => Some($kind::Default),
            Pointer => Some($kind::Pointer),
            Text => Some($kind::Text),
            Crosshair => Some($kind::Crosshair),
            Move => Some($kind::Move),
            Wait => Some($kind::Wait),
            NotAllowed => Some($kind::NotAllowed),
            EwResize => Some($kind::EwResize),
            NsResize => Some($kind::NsResize),
            Grab => Some($kind::Grab),
            Grabbing => Some($kind::Grabbing),
        }
    }};
}
pub(super) use cursor_for;

#[derive(Default)]
pub(super) struct Input {
    text: keyboard_text::KeyboardText,
    repeat: repeat::Repeat,
    held_keys: Vec<HeldKey>,
    scroll: scroll::ScrollGesture,
    keyboard: Option<(WlSeat, WlKeyboard)>,
    pointer: Option<(WlSeat, mouse_cursor::MousePointer)>,
    pub(super) position: Option<Point>,
    cursor: Option<MouseCursor>,
    pub(super) decoration_press: Option<(WlSurface, super::decor::DecorationPress)>,
    pub(super) modifiers: Modifiers,
    modifiers_pending: bool,
    buttons: u32,
    // Each device can authorize one compositor move or data drag until release.
    presses: Vec<Grab>,
    grab: Option<Grab>,
}

struct HeldKey {
    code: u32,
    logical: Keysym,
    unmodified: Option<Keysym>,
}

impl HeldKey {
    fn event(&self, phase: KeyPhase, modifiers: Modifiers) -> plico_renderer::KeyEvent {
        let mut key = plico_renderer::KeyEvent::logical(phase, key_name(self.logical), modifiers);
        (key.code, key.location) = plico_window::keycode::physical(self.code);
        if let Some(sym) = self.unmodified {
            key.key_without_modifiers = key_name(sym);
        }
        key
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MouseCursor {
    Icon(CursorIcon),
    Hidden,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    Keyboard,
    Mouse,
    Touch(i32),
    Pen(u32),
}

#[derive(Clone)]
pub(super) struct Grab {
    pub key: super::Key,
    pub seat: WlSeat,
    pub serial: u32,
    origin: Origin,
    pub(super) at: std::time::Instant,
}
impl Grab {
    pub fn new(key: super::Key, seat: &WlSeat, serial: u32, origin: Origin) -> Self {
        Self {
            key,
            seat: seat.clone(),
            serial,
            origin,
            at: std::time::Instant::now(),
        }
    }
}

impl Input {
    fn owns_keyboard(&self, keyboard: &WlKeyboard) -> bool {
        self.keyboard
            .as_ref()
            .is_some_and(|(_, current)| current == keyboard)
    }
    pub fn remember(&mut self, grab: Grab) {
        self.grab = Some(grab);
    }
    pub fn press(&mut self, grab: Grab) {
        self.release(grab.origin);
        self.presses.push(grab.clone());
        self.remember(grab);
    }
    pub fn release(&mut self, origin: Origin) {
        self.presses.retain(|g| g.origin != origin);
    }
    pub fn latest_press(&self, key: super::Key) -> Option<&Grab> {
        self.presses.iter().rev().find(|g| g.key == key)
    }
    pub fn take_press(&mut self, key: super::Key, touch: Option<bool>) -> Option<Grab> {
        let index = self.presses.iter().rposition(|g| {
            g.key == key && touch.is_none_or(|t| t == matches!(g.origin, Origin::Touch(_)))
        })?;
        Some(self.presses.remove(index))
    }
    pub fn take_pointer_press(
        &mut self,
        key: super::Key,
        pointer: plico_renderer::PointerProperties,
        serial: u32,
    ) -> Option<Grab> {
        use plico_renderer::PointerType;
        let origin = match pointer.pointer_type {
            PointerType::Mouse => Origin::Mouse,
            PointerType::Touch if pointer.primary => Origin::Touch(pointer.id.lo as i32),
            PointerType::Pen => Origin::Pen(pointer.id.lo),
            _ => return None,
        };
        let index = self
            .presses
            .iter()
            .position(|g| g.key == key && g.origin == origin && g.serial == serial)?;
        Some(self.presses.remove(index))
    }
    pub fn press_serial(&self, key: super::Key, origin: Origin) -> Option<u32> {
        self.presses
            .iter()
            .find(|g| g.key == key && g.origin == origin)
            .map(|g| g.serial)
    }
    pub fn recent(&self) -> Option<&Grab> {
        self.grab
            .as_ref()
            .filter(|g| g.at.elapsed() < std::time::Duration::from_secs(1))
    }
    pub fn popup_grab(&mut self, key: super::Key) -> Option<Grab> {
        self.recent().filter(|g| g.key == key)?;
        self.grab.take()
    }
    pub fn cancel_grab(&mut self, origin: Origin) {
        self.release(origin);
        self.grab.take_if(|g| g.origin == origin);
    }
    pub fn cancel_touch_grabs(&mut self) {
        self.presses
            .retain(|g| !matches!(g.origin, Origin::Touch(_)));
        self.grab.take_if(|g| matches!(g.origin, Origin::Touch(_)));
    }
    pub fn remove(&mut self, key: super::Key) {
        self.presses.retain(|g| g.key != key);
        self.grab.take_if(|g| g.key == key);
    }
}

mod keyboard_text;
mod mouse_cursor;
pub(crate) use seat::SeatRegistry;
mod removal;
mod repeat;
mod scroll;
mod seat;
pub(super) use removal::retain_teardown_events;

use plico_window::keycode::key_name;
impl Devices {
    pub(super) fn cancel_surface_pointer(&mut self, windows: &mut Windows) {
        let position = self.input.position;
        self.input.reset_pointer();
        if let Some(position) = position {
            self.pointer_event(windows, PointerPhase::Cancel, position, None);
        }
        self.pointer_target = None;
    }

    pub(super) fn keyboard_enter(
        &mut self,
        windows: &mut Windows,
        target: Option<super::Key>,
        serial: u32,
    ) {
        self.input.repeat.stop();
        if self.keyboard_target.is_some() && self.keyboard_target != target {
            self.keyboard_leave(windows);
        }
        self.keyboard_target = target;
        self.clipboard.input(&self.seat, serial);
        self.primary.input(&self.seat, serial);
        if let Some(w) = target.and_then(|k| windows.get_mut(&k)) {
            w.selection.focus(self.id, &self.clipboard);
            if w.focused_seats.is_empty() {
                w.metrics.focused = true;
                w.input_from(self.id).push(UiEvent::Focus(true));
            }
            if !w.focused_seats.iter().any(|&(id, _)| id == self.id) {
                w.focused_seats.insert(0, (self.id, self.input.modifiers));
            }
            // Like Winit, accept modifiers sent before enter (Mutter).
            if std::mem::take(&mut self.input.modifiers_pending) {
                w.publish_modifiers(self.id, self.input.modifiers);
            }
        }
    }
    pub(super) fn keyboard_leave(&mut self, windows: &mut Windows) {
        self.constraint.reset();
        self.input.modifiers = Modifiers::empty();
        self.input.modifiers_pending = false;
        self.input.text.reset_compose();
        self.input.repeat.stop();
        self.input.cancel_grab(Origin::Keyboard);
        if let Some(w) = self
            .keyboard_target
            .take()
            .and_then(|k| windows.get_mut(&k))
        {
            let mut events = w.input_from(self.id);
            for held in self.input.held_keys.drain(..) {
                let mut key = held.event(KeyPhase::Up, Modifiers::empty());
                key.synthetic = true;
                events.push(UiEvent::Key(key));
            }
            if self.ime.legacy_input() {
                self.ime
                    .deactivate_legacy(&self.seat, &mut w.input_from(self.id));
                self.ime_target = None;
            }
            w.selection.blur(self.id);
            let previous = w.focused_seats.last().copied();
            w.focused_seats.retain(|&(id, _)| id != self.id);
            if w.focused_seats.is_empty() {
                w.metrics.focused = false;
                w.input_from(self.id)
                    .push(UiEvent::ModifiersChanged(Modifiers::empty()));
                w.input_from(self.id).push(UiEvent::Focus(false));
            } else if let (Some((_, before)), Some(&(_, after))) =
                (previous, w.focused_seats.last())
                && before != after
            {
                w.input_from(self.id).push(UiEvent::ModifiersChanged(after));
            }
        } else {
            self.input.held_keys.clear();
        }
    }
    fn key(&mut self, windows: &mut Windows, e: KeyEvent, phase: KeyPhase, repeat: bool) {
        let Some(w) = self.keyboard_target.and_then(|k| windows.get_mut(&k)) else {
            return;
        };
        let mods = self.input.modifiers;
        let allow_text = (!mods.control() || mods.alt()) && !mods.meta();
        let identity = HeldKey {
            code: e.raw_code,
            logical: e.keysym,
            unmodified: self.input.text.keysym_without_modifiers(e.raw_code),
        };
        let held = self
            .input
            .held_keys
            .iter()
            .position(|key| key.code == e.raw_code);
        let mut key = identity.event(phase, mods);
        match (phase, repeat, held) {
            (KeyPhase::Down, false, None) => self.input.held_keys.push(identity),
            (KeyPhase::Up, _, Some(index)) => {
                self.input.held_keys.remove(index);
            }
            // A pressed key can follow focus to another surface. Its release
            // and repeats still belong to the surface that received the press.
            (KeyPhase::Up, _, None) | (KeyPhase::Down, true, None) => return,
            _ => {}
        }
        let keysym = e.keysym;
        let text = self.input.text.text(e, phase, repeat, allow_text);
        key.text_with_all_modifiers = text.clone();
        key.text = if mods.control() {
            keysym.key_char().map(|c| c.to_string())
        } else {
            text.clone()
        };
        key.repeat = repeat;
        w.input_from(self.id).push(UiEvent::Key(key));
        if phase == KeyPhase::Down
            && !(self.ime_target == self.keyboard_target && self.ime.composing())
            && allow_text
            && let Some(s) = text.filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        {
            w.input_from(self.id).push(UiEvent::TextInput(s));
        }
    }
    fn pointer_event(
        &mut self,
        windows: &mut Windows,
        phase: PointerPhase,
        position: Point,
        button: Option<PointerButton>,
    ) {
        let Some(w) = self.pointer_target.and_then(|k| windows.get_mut(&k)) else {
            return;
        };
        let serial = self.input.press_serial(w.metrics.window_key, Origin::Mouse);
        w.input_from(self.id)
            .with_press_serial(serial)
            .push(UiEvent::Pointer(plico_renderer::PointerEvent {
                phase,
                position,
                button,
                buttons: self.input.buttons,
                modifiers: self.input.modifiers,
                properties: plico_renderer::PointerProperties {
                    id: plico_renderer::PointerId { lo: 0, hi: self.id },
                    pointer_type: plico_renderer::PointerType::Mouse,
                    ..Default::default()
                },
            }));
    }
}

impl State {
    pub(super) fn next_key_repeat(&self) -> Option<Instant> {
        self.devices
            .iter()
            .filter_map(|seat| seat.input.repeat.deadline())
            .min()
    }

    pub(super) fn repeat_keys(&mut self) {
        let mut now = None;
        for seat in &mut self.devices {
            if seat.input.repeat.deadline().is_some()
                && let Some((code, time)) = seat
                    .input
                    .repeat
                    .poll(*now.get_or_insert_with(Instant::now))
                && let Some(event) = seat.input.text.repeat_event(code, time)
            {
                seat.key(&mut self.windows, event, KeyPhase::Down, true);
            }
        }
    }
}

impl KeyboardHandler for State {
    fn enter(
        &mut self,
        _: &Connection,
        _: &Queue,
        keyboard: &WlKeyboard,
        surface: &WlSurface,
        serial: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        let target = self.owner(surface);
        let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| d.input.owns_keyboard(keyboard))
        else {
            return;
        };
        d.keyboard_enter(&mut self.windows, target, serial);
    }
    fn leave(&mut self, _: &Connection, _: &Queue, keyboard: &WlKeyboard, _: &WlSurface, _: u32) {
        let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| d.input.owns_keyboard(keyboard))
        else {
            return;
        };
        d.keyboard_leave(&mut self.windows);
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &Queue,
        keyboard: &WlKeyboard,
        serial: u32,
        e: KeyEvent,
    ) {
        let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| d.input.owns_keyboard(keyboard))
        else {
            return;
        };
        if let (Some(key), Some((seat, _))) = (d.keyboard_target, &d.input.keyboard) {
            d.clipboard.input(seat, serial);
            d.primary.input(seat, serial);
            d.input.grab = Some(Grab::new(key, seat, serial, Origin::Keyboard));
            if d.input.text.repeats(e.raw_code) {
                d.input.repeat.start(&e, Instant::now());
            }
        }
        d.key(&mut self.windows, e, KeyPhase::Down, false);
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &Queue,
        keyboard: &WlKeyboard,
        _: u32,
        e: KeyEvent,
    ) {
        let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| d.input.owns_keyboard(keyboard))
        else {
            return;
        };
        d.key(&mut self.windows, e, KeyPhase::Down, true);
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &Queue,
        keyboard: &WlKeyboard,
        _: u32,
        e: KeyEvent,
    ) {
        let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| d.input.owns_keyboard(keyboard))
        else {
            return;
        };
        d.input.repeat.release(e.raw_code);
        d.key(&mut self.windows, e, KeyPhase::Up, false);
    }
    fn update_keymap(
        &mut self,
        _: &Connection,
        _: &Queue,
        keyboard: &WlKeyboard,
        map: smithay_client_toolkit::seat::keyboard::Keymap<'_>,
    ) {
        let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| d.input.owns_keyboard(keyboard))
        else {
            return;
        };
        d.input.repeat.stop();
        d.input.text.update_keymap(map.as_string());
    }

    fn update_repeat_info(
        &mut self,
        _: &Connection,
        _: &Queue,
        keyboard: &WlKeyboard,
        info: RepeatInfo,
    ) {
        if let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| d.input.owns_keyboard(keyboard))
        {
            d.input.repeat.update(info, Instant::now());
        }
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &Queue,
        keyboard: &WlKeyboard,
        _: u32,
        m: XkbModifiers,
        raw: RawModifiers,
        group: u32,
    ) {
        let Some(d) = self
            .devices
            .iter_mut()
            .find(|d| d.input.owns_keyboard(keyboard))
        else {
            return;
        };
        d.input.text.update_modifiers(raw, group);
        let mut mods = Modifiers::empty();
        mods.set(Modifiers::SHIFT, m.shift);
        mods.set(Modifiers::CONTROL, m.ctrl);
        mods.set(Modifiers::META, m.logo);
        mods.set(Modifiers::ALT, m.alt);
        d.input.modifiers = mods;
        if let Some(w) = d.keyboard_target.and_then(|k| self.windows.get_mut(&k)) {
            w.publish_modifiers(d.id, mods);
        } else {
            d.input.modifiers_pending = true;
        }
    }
}

impl super::Toplevel {
    fn publish_modifiers(&mut self, seat: u32, modifiers: Modifiers) {
        if let Some(index) = self.focused_seats.iter().position(|&(id, _)| id == seat) {
            self.focused_seats.remove(index);
            self.focused_seats.push((seat, modifiers));
            self.input_from(seat)
                .push(UiEvent::ModifiersChanged(modifiers));
        }
    }
}

impl PointerHandler for State {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        qh: &Queue,
        pointer: &WlPointer,
        events: &[PointerEvent],
    ) {
        let Some(i) = self.devices.iter().position(|d| {
            d.input
                .pointer
                .as_ref()
                .is_some_and(|(_, p)| p.pointer() == pointer)
        }) else {
            return;
        };
        use PointerEventKind::*;
        for e in events {
            let owner = self.owner(&e.surface);
            let decoration = if owner.is_none() {
                self.decoration_owner(&e.surface)
            } else {
                None
            };
            let input = &mut self.devices[i].input;
            if matches!(e.kind, Enter { .. } | Leave { .. }) {
                input.invalidate_cursor();
                input.decoration_press = None;
            }
            if let Some(key) = decoration {
                self.windows
                    .get_mut(&key)
                    .unwrap()
                    .decoration_pointer(qh, e, input, &self.shm);
                continue;
            }
            if matches!(
                e.kind,
                Press {
                    button: BTN_LEFT,
                    ..
                } | Release {
                    button: BTN_LEFT,
                    ..
                }
            ) {
                input.decoration_press = None;
            }
            let Some(key) = owner else { continue };
            let d = &mut self.devices[i];
            d.pointer_target = Some(key);
            let position = Point {
                x: e.position.0,
                y: e.position.1,
            };
            d.input.position = Some(position);
            match e.kind {
                Enter { .. } => {
                    d.pointer_event(&mut self.windows, PointerPhase::Enter, position, None);
                }
                Leave { .. } => {
                    d.constraint.release(key);
                    d.cancel_scroll(&mut self.windows);
                    d.input.position = None;
                    d.input.cancel_grab(Origin::Mouse);
                    if d.input.buttons != 0 {
                        d.input.buttons = 0;
                        d.pointer_event(&mut self.windows, PointerPhase::Cancel, position, None);
                    }
                    d.pointer_event(&mut self.windows, PointerPhase::Leave, position, None);
                    d.pointer_target = None;
                }
                Motion { .. } => {
                    d.pointer_event(&mut self.windows, PointerPhase::Move, position, None)
                }
                Press { button, .. } | Release { button, .. } => {
                    if let Press { serial, .. } = e.kind
                        && let Some((seat, _)) = &d.input.pointer
                    {
                        d.clipboard.input(seat, serial);
                        d.primary.input(seat, serial);
                        let grab = Grab::new(key, seat, serial, Origin::Mouse);
                        if button == BTN_LEFT {
                            d.input.press(grab);
                        } else {
                            d.input.remember(grab);
                        }
                    } else if button == BTN_LEFT {
                        d.input.release(Origin::Mouse);
                    }
                    let history_key = match button {
                        BTN_SIDE | BTN_BACK => Some("BrowserBack"),
                        BTN_EXTRA | BTN_FORWARD => Some("BrowserForward"),
                        _ => None,
                    };
                    if let Some(name) = history_key {
                        let phase = if matches!(e.kind, Press { .. }) {
                            KeyPhase::Down
                        } else {
                            KeyPhase::Up
                        };
                        self.windows
                            .get_mut(&key)
                            .unwrap()
                            .input_from(d.id)
                            .push(UiEvent::Key(plico_renderer::KeyEvent::logical(
                                phase,
                                name,
                                d.input.modifiers,
                            )));
                        continue;
                    }
                    let (button, mask) = match button {
                        BTN_LEFT => (PointerButton::Primary, PointerButton::Primary.mask()),
                        BTN_RIGHT => (PointerButton::Secondary, PointerButton::Secondary.mask()),
                        BTN_MIDDLE => (PointerButton::Auxiliary, PointerButton::Auxiliary.mask()),
                        // The evdev mouse range ends before BTN_JOYSTICK.
                        BTN_SIDE..=0x11f => {
                            let button = PointerButton::Other((button - BTN_LEFT) as u16);
                            (button, button.mask())
                        }
                        other => (PointerButton::Other(other as u16), 0),
                    };
                    let phase = if matches!(e.kind, Press { .. }) {
                        d.input.buttons |= mask;
                        PointerPhase::Down
                    } else {
                        d.input.buttons &= !mask;
                        PointerPhase::Up
                    };
                    d.pointer_event(&mut self.windows, phase, position, Some(button));
                }
                Axis {
                    horizontal: x,
                    vertical: y,
                    source,
                    ..
                } => {
                    let mut events = self.windows.get_mut(&key).unwrap().input_from(d.id);
                    d.input.scroll.axis(
                        x,
                        y,
                        source,
                        position,
                        |position, [delta_x, delta_y], delta_mode, phase| {
                            events.push(UiEvent::Wheel(WheelEvent {
                                position,
                                delta_x,
                                delta_y,
                                modifiers: d.input.modifiers,
                                delta_mode,
                                phase,
                            }))
                        },
                    );
                }
            }
        }
    }
}

impl Devices {
    pub(super) fn cancel_scroll(&mut self, windows: &mut Windows) {
        if let Some(position) = self.input.scroll.cancel()
            && let Some(w) = self.pointer_target.and_then(|key| windows.get_mut(&key))
        {
            w.input_from(self.id).push(UiEvent::Wheel(WheelEvent {
                position,
                delta_x: 0.,
                delta_y: 0.,
                modifiers: self.input.modifiers,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Cancelled,
            }));
        }
    }
}

impl Input {
    pub(super) fn pointer(&self) -> Option<&WlPointer> {
        self.pointer.as_ref().map(|(_, pointer)| pointer.pointer())
    }

    pub(super) fn pointer_seat(&self) -> Option<&WlSeat> {
        self.pointer.as_ref().map(|(seat, _)| seat)
    }

    pub fn reset_pointer(&mut self) {
        self.buttons = 0;
        let _ = self.scroll.cancel();
        self.cancel_grab(Origin::Mouse);
        self.position = None;
        self.invalidate_cursor();
        self.decoration_press = None;
    }

    fn invalidate_cursor(&mut self) {
        self.cursor = None;
        if let Some((_, pointer)) = &mut self.pointer {
            pointer.stop_animation();
        }
    }

    pub fn cursor_deadline(&self) -> Option<Instant> {
        self.pointer
            .as_ref()
            .and_then(|(_, pointer)| pointer.cursor_deadline())
    }

    pub fn animate_cursor(&mut self, now: Instant) {
        if let Some((_, pointer)) = &mut self.pointer {
            pointer.animate_cursor(now);
        }
    }

    pub fn update_cursor(&mut self, conn: &Connection, style: plico::CursorStyle, shm: &Shm) {
        if self.position.is_some() {
            self.set_cursor(
                conn,
                cursor_for!(style, CursorIcon).map_or(MouseCursor::Hidden, MouseCursor::Icon),
                shm,
            );
        }
    }
    pub fn set_decoration_cursor(&mut self, conn: &Connection, icon: CursorIcon, shm: &Shm) {
        self.set_cursor(conn, MouseCursor::Icon(icon), shm);
    }
    fn set_cursor(&mut self, conn: &Connection, cursor: MouseCursor, shm: &Shm) {
        if self.cursor == Some(cursor) {
            return;
        }
        if let Some((_, pointer)) = &mut self.pointer
            && pointer.set_cursor(conn, cursor, shm)
        {
            self.cursor = Some(cursor);
        }
    }

    pub fn rescale_cursor(
        &mut self,
        conn: &Connection,
        surface: &WlSurface,
        shm: &Shm,
        scale: i32,
    ) {
        if let Some((_, pointer)) = &mut self.pointer
            && pointer.surface() == surface
            && pointer.rescale(scale)
            && let Some(cursor) = self.cursor
        {
            pointer.set_cursor(conn, cursor, shm);
        }
    }

    pub fn refresh_legacy_cursor(
        &mut self,
        conn: &Connection,
        shm: &Shm,
        output: &smithay_client_toolkit::output::OutputState,
        changed_surface: Option<&WlSurface>,
        removed: Option<&wayland_client::protocol::wl_output::WlOutput>,
    ) {
        let Some((_, pointer)) = &mut self.pointer else {
            return;
        };
        let surface = pointer.surface();
        if !(3..6).contains(&surface.version())
            || changed_surface.is_some_and(|changed| changed != surface)
        {
            return;
        }
        let Some(data) = surface.data::<SurfaceData<()>>() else {
            return;
        };
        let scale = data
            .outputs()
            .filter(|candidate| removed != Some(candidate))
            .filter_map(|candidate| output.info(&candidate).map(|info| info.scale_factor))
            .max();
        if let Some(scale) = scale
            && pointer.rescale(scale)
            && let Some(cursor) = self.cursor
        {
            pointer.set_cursor(conn, cursor, shm);
        }
    }
}

#[test]
fn key_names_follow_tree_conventions() {
    assert_eq!(key_name(Keysym::ISO_Left_Tab), "Tab");
    assert_eq!(key_name(Keysym::BackSpace), "Backspace");
    assert_eq!(key_name(Keysym::Return), "Enter");
    assert_eq!(key_name(Keysym::Escape), "Escape");
    assert_eq!(key_name(Keysym::a), "a");
}
