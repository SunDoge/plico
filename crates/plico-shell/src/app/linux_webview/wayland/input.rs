use super::*;
use crate::app::embedded_views::{accepts_pointer, view_outline};
use glib::translate::ToGlibPtr;
use plico_renderer::{
    GesturePhase, KeyPhase, Modifiers, PointerButton, PointerId, PointerPhase, PointerType,
    WHEEL_LINE_DELTA,
};
#[derive(Default)]
pub(in crate::app::linux_webview) struct Routing {
    pub(in crate::app::linux_webview) focused: Option<EmbeddedViewKey>,
    pinch: Option<(u32, EmbeddedViewKey)>,
    capture: HashMap<plico_renderer::PointerId, EmbeddedViewKey>,
}
pub(in crate::app::linux_webview) enum Input {
    Pointer(PointerPhase, Point, u32, u32, Modifiers),
    Touch(PointerPhase, PointerId, Point, Modifiers, bool),
    Scroll(Point, f64, f64, Modifiers),
    Key(plico_renderer::KeyEvent),
    Focus,
    Blur,
    Ime(plico_renderer::ImeEvent, Option<u64>),
    CancelTouches,
    Pinch(GesturePhase, f64),
}
impl Routing {
    pub(in crate::app::linux_webview) fn retain(&mut self, views: &[EmbeddedViewPlacement]) {
        let active = |k: EmbeddedViewKey| views.iter().any(|v| v.interactive && v.key == k);
        self.focused = self.focused.filter(|&k| active(k));
        self.capture.retain(|_, k| active(*k));
        // Place cancels the browser-side gesture for hidden or disabled pages.
        self.pinch = self.pinch.filter(|&(_, key)| active(key));
    }

    fn cancel_pinch(&mut self, thread: &BrowserThread) {
        if let Some((_, key)) = self.pinch.take() {
            let _ = thread.send(Command::Input(
                key,
                Input::Pinch(GesturePhase::Cancelled, 0.),
            ));
        }
    }
    pub(in crate::app::linux_webview) fn pinch(
        &mut self,
        thread: &BrowserThread,
        seat: u32,
        position: Option<plico_renderer::Point>,
        delta: f64,
        phase: GesturePhase,
        views: &[EmbeddedViewPlacement],
    ) -> bool {
        if phase == GesturePhase::Started {
            if let Some((owner, _)) = self.pinch {
                if owner != seat {
                    return false;
                }
                self.cancel_pinch(thread);
            }
            let Some(p) = position else {
                return false;
            };
            let Some(view) = views
                .iter()
                .rev()
                .find(|v| accepts_pointer(v, &view_outline(v), Point::new(p.x, p.y)))
            else {
                return false;
            };
            self.pinch = Some((seat, view.key));
        }
        let Some((owner, key)) = self.pinch else {
            return false;
        };
        if owner != seat {
            return false;
        }
        if matches!(phase, GesturePhase::Ended | GesturePhase::Cancelled) {
            self.pinch = None;
        }
        let _ = thread.send(Command::Input(key, Input::Pinch(phase, delta)));
        true
    }

    pub(in crate::app::linux_webview) fn input(
        &mut self,
        thread: &BrowserThread,
        event: &UiEvent,
        ime_client: Option<u64>,
        views: &[EmbeddedViewPlacement],
    ) -> bool {
        let hit = |p: plico_renderer::Point| {
            views
                .iter()
                .rev()
                .find(|v| accepts_pointer(v, &view_outline(v), Point::new(p.x, p.y)))
        };
        let local = |v: &EmbeddedViewPlacement, p: plico_renderer::Point| {
            Point::new(
                (p.x - v.frame[0]) / (v.frame[2] - v.frame[0]),
                (p.y - v.frame[1]) / (v.frame[3] - v.frame[1]),
            )
        };
        let (key, input) = match event {
            UiEvent::Pointer(p) => {
                let touch = p.properties.pointer_type == PointerType::Touch;
                let v = self
                    .capture
                    .get(&p.properties.id)
                    .copied()
                    .and_then(|k| views.iter().find(|v| v.key == k))
                    .or_else(|| {
                        if !touch || p.phase == PointerPhase::Down {
                            hit(p.position)
                        } else {
                            None
                        }
                    });
                if p.phase == PointerPhase::Down {
                    let next = v.map(|v| v.key);
                    if let Some(k) = next {
                        self.capture.insert(p.properties.id, k);
                    }
                    if self.focused != next
                        && let Some(k) = self.focused.take()
                    {
                        let _ = thread.send(Command::Input(k, Input::Blur));
                    }
                    if self.focused != next
                        && let Some(k) = next
                    {
                        let _ = thread.send(Command::Input(k, Input::Focus));
                    }
                    self.focused = next;
                }
                if matches!(p.phase, PointerPhase::Up | PointerPhase::Cancel) {
                    self.capture.remove(&p.properties.id);
                }
                let Some(v) = v else {
                    return false;
                };
                if touch {
                    return thread
                        .send(Command::Input(
                            v.key,
                            Input::Touch(
                                p.phase,
                                p.properties.id,
                                local(v, p.position),
                                p.modifiers,
                                p.properties.primary,
                            ),
                        ))
                        .is_ok();
                }
                let button = match p.button {
                    Some(PointerButton::Auxiliary) => 2,
                    Some(PointerButton::Secondary) => 3,
                    _ => 1,
                };
                (
                    v.key,
                    Input::Pointer(
                        p.phase,
                        local(v, p.position),
                        button,
                        p.buttons,
                        p.modifiers,
                    ),
                )
            }
            UiEvent::Wheel(w) => {
                let Some(v) = hit(w.position) else {
                    return false;
                };
                (
                    v.key,
                    Input::Scroll(local(v, w.position), w.delta_x, w.delta_y, w.modifiers),
                )
            }
            UiEvent::Ime(event) => {
                let Some(key) = self.focused else {
                    return false;
                };
                (key, Input::Ime(event.clone(), ime_client))
            }
            UiEvent::Key(k) => {
                let Some(key) = self.focused else {
                    return false;
                };
                (key, Input::Key(k.clone()))
            }
            UiEvent::Focus(false) => {
                self.cancel_pinch(thread);
                for (_, key) in self.capture.drain() {
                    let _ = thread.send(Command::Input(key, Input::CancelTouches));
                }
                if let Some(k) = self.focused.take() {
                    let _ = thread.send(Command::Input(k, Input::Blur));
                }
                return false;
            }
            UiEvent::TextInput(_) => return self.focused.is_some(),
            _ => return false,
        };
        thread.send(Command::Input(key, input)).is_ok()
    }
}

fn mods(m: Modifiers) -> u32 {
    use gdk::ModifierType as M;
    let mut value = M::empty();
    value.set(M::CONTROL_MASK, m.control());
    value.set(M::SHIFT_MASK, m.shift());
    value.set(M::MOD1_MASK, m.alt());
    value.set(M::SUPER_MASK, m.meta());
    value.bits()
}
fn keyval(key: &str, shift: bool) -> u32 {
    let name = match key {
        "Tab" if shift => "ISO_Left_Tab",
        "Enter" => "Return",
        "Backspace" => "BackSpace",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "PageUp" => "Page_Up",
        "PageDown" => "Page_Down",
        _ if key.chars().count() == 1 => {
            return *gdk::keys::Key::from_unicode(key.chars().next().unwrap());
        }
        _ => key,
    };
    *gdk::keys::Key::from_name(name)
}
#[derive(Default)]
pub(super) struct Contacts {
    next: u32,
    active: HashMap<PointerId, Contact>,
}

#[derive(Clone)]
struct Contact {
    device: gdk::Device,
    sequence: u32,
    primary: bool,
    position: Point,
    modifiers: Modifiers,
}

impl Contacts {
    pub(super) fn cancel(&mut self, browser: &webkit2gtk::WebView) {
        for (_, c) in self.active.drain() {
            send_touch(browser, gdk::EventType::TouchCancel, c);
        }
    }

    fn input(
        &mut self,
        browser: &webkit2gtk::WebView,
        phase: PointerPhase,
        id: PointerId,
        position: Point,
        modifiers: Modifiers,
        primary: bool,
    ) {
        use gdk::EventType as Event;
        let (kind, sequence, device) =
            match phase {
                PointerPhase::Down => {
                    if self.active.contains_key(&id) {
                        return;
                    }
                    let Some(device) = browser.display().default_seat().and_then(|seat| {
                        seat.slaves(gdk::SeatCapabilities::TOUCH).into_iter().next()
                    }) else {
                        return;
                    };
                    self.next = self.next.wrapping_add(1).max(1);
                    browser.grab_focus();
                    (Event::TouchBegin, self.next, device)
                }
                PointerPhase::Move | PointerPhase::Up | PointerPhase::Cancel => {
                    let Some(c) = self.active.remove(&id) else {
                        return;
                    };
                    let kind = match phase {
                        PointerPhase::Move => Event::TouchUpdate,
                        PointerPhase::Up => Event::TouchEnd,
                        _ => Event::TouchCancel,
                    };
                    (kind, c.sequence, c.device)
                }
                _ => return,
            };
        let c = Contact {
            sequence,
            position,
            modifiers,
            device,
            primary,
        };
        if matches!(kind, Event::TouchBegin | Event::TouchUpdate) {
            self.active.insert(id, c.clone());
        }
        send_touch(browser, kind, c);
    }
}

fn send_touch(browser: &webkit2gtk::WebView, kind: gdk::EventType, contact: Contact) {
    let Some(window) = browser.window() else {
        return;
    };
    let mut event = gdk::Event::new(kind);
    let master = contact.device.associated_device();
    event.set_device(master.as_ref().or(Some(&contact.device)));
    event.set_source_device(Some(&contact.device));
    let native: *mut gdk::ffi::GdkEvent = event.to_glib_none().0;
    // SAFETY: the event was allocated with a touch variant and owns the window
    // reference. As in GDK's Wayland backend, sequence is an opaque integer token
    // carried in a pointer slot. Neither GDK nor WebKit dereferences it.
    unsafe {
        let touch = &mut (*native).touch;
        touch.window = window.to_glib_full();
        touch.time = (glib::monotonic_time() / 1000) as u32;
        touch.x = contact.position.x * f64::from(browser.allocated_width());
        touch.y = contact.position.y * f64::from(browser.allocated_height());
        (touch.x_root, touch.y_root) = (touch.x, touch.y);
        touch.state = mods(contact.modifiers);
        touch.emulating_pointer = i32::from(contact.primary);
        touch.sequence = contact.sequence as usize as *mut gdk::ffi::GdkEventSequence;
    }
    browser.event(&event);
}

impl Input {
    pub(super) fn send(self, browser: &webkit2gtk::WebView, contacts: &mut Contacts) {
        if let Self::Touch(phase, id, position, modifiers, primary) = self {
            return contacts.input(browser, phase, id, position, modifiers, primary);
        }
        if matches!(self, Self::CancelTouches) {
            return contacts.cancel(browser);
        }
        use gdk::EventType as E;
        let Some(window) = browser.window() else {
            return;
        };
        let display = window.display();
        let Some(seat) = display.default_seat() else {
            return;
        };
        let kind = match self {
            Self::Key(ref k) if k.phase == KeyPhase::Down => E::KeyPress,
            Self::Key(_) => E::KeyRelease,
            Self::Pointer(PointerPhase::Down, ..) => {
                browser.grab_focus();
                E::ButtonPress
            }
            Self::Pointer(PointerPhase::Up | PointerPhase::Cancel, ..) => E::ButtonRelease,
            Self::Pointer(..) => E::MotionNotify,
            Self::Scroll(..) => E::Scroll,
            Self::Focus | Self::Blur => E::FocusChange,
            Self::Touch(..) | Self::CancelTouches | Self::Ime(..) | Self::Pinch(..) => {
                unreachable!()
            }
        };
        let device = if matches!(self, Self::Key(_) | Self::Focus | Self::Blur) {
            seat.keyboard()
        } else {
            seat.pointer()
        };
        let Some(device) = device else {
            return;
        };
        let mut event = gdk::Event::new(kind);
        event.set_device(Some(&device));
        event.set_source_device(Some(&device));
        let raw: *mut gdk::ffi::GdkEvent = event.to_glib_none().0;
        let xy = |p: Point| {
            (
                p.x * f64::from(browser.allocated_width()),
                p.y * f64::from(browser.allocated_height()),
            )
        };
        let time = (glib::monotonic_time() / 1000) as u32;
        // SAFETY: the selected GDK event type determines the active union member.
        // gdk_event_free releases the full window reference when event drops.
        unsafe {
            (*raw).any.window = window.to_glib_full();
            match self {
                Self::Key(k) => {
                    let e = &mut (*raw).key;
                    e.time = time;
                    e.state = mods(k.modifiers);
                    e.keyval = keyval(&k.key, k.modifiers.shift());
                    if let Some(key) = gdk::Keymap::for_display(&display)
                        .and_then(|map| map.entries_for_keyval(e.keyval).into_iter().next())
                    {
                        e.hardware_keycode = key.keycode() as u16;
                        e.group = key.group() as u8;
                    }
                }
                Self::Pointer(_, p, _, buttons, m) if kind == E::MotionNotify => {
                    let e = &mut (*raw).motion;
                    e.time = time;
                    (e.x, e.y) = xy(p);
                    e.state = mods(m) | ((buttons & 7) << 8);
                }
                Self::Pointer(_, p, b, _, m) => {
                    let e = &mut (*raw).button;
                    e.time = time;
                    (e.x, e.y) = xy(p);
                    e.button = b;
                    e.state = mods(m);
                }
                Self::Scroll(p, x, y, m) => {
                    let e = &mut (*raw).scroll;
                    e.time = time;
                    (e.x, e.y) = xy(p);
                    e.direction = gdk::ffi::GDK_SCROLL_SMOOTH;
                    e.delta_x = x / WHEEL_LINE_DELTA;
                    e.delta_y = y / WHEEL_LINE_DELTA;
                    e.state = mods(m);
                }
                Self::Touch(..) | Self::CancelTouches | Self::Ime(..) | Self::Pinch(..) => {
                    unreachable!()
                }
                Self::Focus | Self::Blur => {
                    (*raw).focus_change.in_ = i16::from(matches!(self, Self::Focus));
                }
            }
        }
        browser.event(&event);
    }
}
