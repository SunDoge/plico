use super::*;
use plico_renderer::{
    GesturePhase, KeyEvent, KeyPhase, Modifiers, Point, PointerButton, PointerEvent, PointerPhase,
    WHEEL_LINE_DELTA, WheelDeltaMode, WheelEvent,
};
use plico_window::keycode::{key_name, physical};
use x11rb::protocol::Event;
use xkb::x11;

pub fn keyboard(conn: &XCBConnection) -> Result<xkb::State, Whatever> {
    if !x11::setup_xkb_extension(
        conn,
        1,
        0,
        x11::SetupXkbExtensionFlags::NoFlags,
        &mut 0,
        &mut 0,
        &mut 0,
        &mut 0,
    ) {
        snafu::whatever!("XKB unavailable");
    }
    let device = x11::get_core_keyboard_device_id(conn);
    if device < 0 {
        snafu::whatever!("Missing core X11 keyboard");
    }
    let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let map = x11::keymap_new_from_device(&ctx, conn, device, xkb::KEYMAP_COMPILE_NO_FLAGS);
    Ok(xkb::State::new(&map))
}
fn mods(state: KeyButMask) -> Modifiers {
    let mut m = Modifiers::empty();
    m.set(Modifiers::SHIFT, state.contains(KeyButMask::SHIFT));
    m.set(Modifiers::CONTROL, state.contains(KeyButMask::CONTROL));
    m.set(Modifiers::ALT, state.contains(KeyButMask::MOD1));
    m.set(Modifiers::META, state.contains(KeyButMask::MOD4));
    m
}
impl Client {
    fn point(&self, x: i16, y: i16) -> Point {
        Point {
            x: f64::from(x) / self.surface.scale,
            y: f64::from(y) / self.surface.scale,
        }
    }
    fn pointer(
        &mut self,
        phase: PointerPhase,
        position: Point,
        state: KeyButMask,
        button: Option<PointerButton>,
    ) {
        self.events.push(UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button,
            buttons: self.buttons,
            modifiers: mods(state),
            properties: Default::default(),
        }));
    }
}
impl X11Loop {
    fn client(&mut self, id: Window) -> Option<&mut Client> {
        self.windows.values_mut().find(|w| w.surface.id.get() == id)
    }
    pub fn event(&mut self, event: Event) {
        match event {
            Event::RandrScreenChangeNotify(_) | Event::RandrNotify(_) => {
                self.monitors = monitor::query(&self.conn, self.screen);
            }
            Event::MappingNotify(_) => {
                if let Ok(keyboard) = keyboard(&self.conn) {
                    self.keyboard = keyboard;
                }
            }
            Event::UnmapNotify(e) => {
                if let Some(w) = self.client(e.window) {
                    w.unmapped = true;
                    w.metrics.occluded = true;
                }
            }
            Event::MapNotify(e) => {
                if let Some(w) = self.client(e.window) {
                    w.unmapped = false;
                    w.metrics.occluded = false;
                    w.dirty = true;
                }
            }
            Event::VisibilityNotify(e) => {
                if let Some(w) = self.client(e.window) {
                    w.metrics.occluded = w.unmapped || e.state == Visibility::FULLY_OBSCURED;
                }
            }
            Event::Expose(e) => {
                if let Some(w) = self.client(e.window) {
                    w.dirty = true;
                }
            }
            Event::ClientMessage(e)
                if e.type_ == self.atoms.WM_PROTOCOLS
                    && e.data.as_data32()[0] == self.atoms.WM_DELETE_WINDOW =>
            {
                if let Some(w) = self.client(e.window) {
                    w.close = true;
                }
            }
            Event::DestroyNotify(e) => {
                if let Some(w) = self.client(e.window) {
                    w.close = true;
                }
            }
            Event::ConfigureNotify(e) => {
                if let Some(w) = self.client(e.window) {
                    let m = &mut w.metrics;
                    m.outer_x = Some(e.x.into());
                    m.outer_y = Some(e.y.into());
                    m.physical_width = e.width.into();
                    m.physical_height = e.height.into();
                    m.logical_width = (f64::from(e.width) / m.scale_factor).round().max(1.) as u32;
                    m.logical_height =
                        (f64::from(e.height) / m.scale_factor).round().max(1.) as u32;
                    if !m.maximized && !m.fullscreen {
                        w.windowed = (m.logical_width, m.logical_height);
                    }
                    *w.surface.extent.lock().unwrap() = [m.physical_width, m.physical_height];
                    w.dirty = true;
                }
            }
            Event::PropertyNotify(e) if e.atom == self.atoms._NET_WM_STATE => {
                let a = &self.atoms;
                if let Ok(cookie) =
                    self.conn
                        .get_property(false, e.window, e.atom, AtomEnum::ATOM, 0, 256)
                    && let Ok(reply) = cookie.reply()
                    && let Some(w) = self
                        .windows
                        .values_mut()
                        .find(|w| w.surface.id.get() == e.window)
                {
                    let has = |a| reply.value32().is_some_and(|mut list| list.any(|v| v == a));
                    w.metrics.maximized =
                        has(a._NET_WM_STATE_MAXIMIZED_HORZ) && has(a._NET_WM_STATE_MAXIMIZED_VERT);
                    w.metrics.fullscreen = has(a._NET_WM_STATE_FULLSCREEN);
                }
            }
            Event::FocusIn(e) | Event::FocusOut(e) => {
                let focused = e.response_type & 127 == FOCUS_IN_EVENT;
                if !focused && e.mode == NotifyMode::NORMAL {
                    for w in self.windows.values_mut().filter(|w| w.popup) {
                        w.close = true;
                    }
                }
                if let Some(w) = self.client(e.event) {
                    w.metrics.focused = focused;
                    if !focused {
                        w.buttons = 0;
                        w.events.push(UiEvent::ModifiersChanged(Modifiers::empty()));
                    }
                    w.events.push(UiEvent::Focus(focused));
                }
            }
            Event::KeyPress(e) | Event::KeyRelease(e) => {
                let phase = if e.response_type & 127 == KEY_PRESS_EVENT {
                    KeyPhase::Down
                } else {
                    KeyPhase::Up
                };
                let state = u32::from(u16::from(e.state));
                let group = (state >> 13) & 3;
                self.keyboard.update_mask(state & 255, 0, 0, 0, 0, group);
                let raw = xkb::Keycode::new(e.detail.into());
                let sym = self.keyboard.key_get_one_sym(raw);
                let m = mods(e.state);
                let mut key = KeyEvent::logical(phase, key_name(sym), m);
                (key.code, key.location) = physical(u32::from(e.detail).saturating_sub(8));
                if let Some(s) = self
                    .keyboard
                    .get_keymap()
                    .key_get_syms_by_level(raw, group, 0)
                    .first()
                {
                    key.key_without_modifiers = key_name(*s);
                }
                let text = self.keyboard.key_get_utf8(raw);
                if phase == KeyPhase::Down && !text.is_empty() {
                    key.text_with_all_modifiers = Some(text.clone());
                    key.text = Some(text.clone());
                }
                if let Some(w) = self.client(e.event) {
                    w.events.push(UiEvent::ModifiersChanged(m));
                    w.events.push(UiEvent::Key(key));
                    if phase == KeyPhase::Down
                        && !m.meta()
                        && (!m.control() || m.alt())
                        && !text.is_empty()
                        && !text.chars().any(char::is_control)
                    {
                        w.events.push(UiEvent::TextInput(text));
                    }
                }
            }
            Event::ButtonPress(e) | Event::ButtonRelease(e) => {
                let root = self.screen().root;
                let moveresize = self.atoms._NET_WM_MOVERESIZE;
                if let Some(w) = self.client(e.event) {
                    let down = e.response_type & 127 == BUTTON_PRESS_EVENT;
                    let position = w.point(e.event_x, e.event_y);
                    w.pointer = [e.root_x.into(), e.root_y.into()];
                    if down
                        && e.detail == 1
                        && let Some(edge) = w.resize_edge(e.event_x, e.event_y)
                    {
                        w.moveresize(root, moveresize, edge);
                        return;
                    }
                    let (button, bit) = match e.detail {
                        1 => (PointerButton::Primary, 1),
                        2 => (PointerButton::Auxiliary, 2),
                        3 => (PointerButton::Secondary, 4),
                        4..=7 => {
                            if down {
                                let delta = if e.detail % 2 == 0 {
                                    -WHEEL_LINE_DELTA
                                } else {
                                    WHEEL_LINE_DELTA
                                };
                                w.events.push(UiEvent::Wheel(WheelEvent {
                                    position,
                                    modifiers: mods(e.state),
                                    delta_mode: WheelDeltaMode::Line,
                                    phase: GesturePhase::Changed,
                                    delta_x: if e.detail >= 6 { delta } else { 0. },
                                    delta_y: if e.detail <= 5 { delta } else { 0. },
                                }));
                            }
                            return;
                        }
                        n => (PointerButton::Other(n.into()), 0),
                    };
                    let phase = if down {
                        w.buttons |= bit;
                        PointerPhase::Down
                    } else {
                        w.buttons &= !bit;
                        PointerPhase::Up
                    };
                    w.pointer(phase, position, e.state, Some(button));
                }
            }
            Event::MotionNotify(e) => {
                if let Some(w) = self.client(e.event) {
                    w.pointer = [e.root_x.into(), e.root_y.into()];
                    if w.buttons == 0 {
                        w.edge = w.resize_edge(e.event_x, e.event_y);
                    }
                    w.pointer(
                        PointerPhase::Move,
                        w.point(e.event_x, e.event_y),
                        e.state,
                        None,
                    );
                }
            }
            Event::EnterNotify(e) | Event::LeaveNotify(e) => {
                if let Some(w) = self.client(e.event) {
                    let phase = if e.response_type & 127 == ENTER_NOTIFY_EVENT {
                        PointerPhase::Enter
                    } else {
                        PointerPhase::Leave
                    };
                    w.edge = if phase == PointerPhase::Enter {
                        w.resize_edge(e.event_x, e.event_y)
                    } else {
                        None
                    };
                    w.pointer(phase, w.point(e.event_x, e.event_y), e.state, None);
                }
            }
            _ => {}
        }
    }
}
