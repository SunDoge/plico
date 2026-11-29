//! The GTK end of the shared desktop Tab chain.

use gtk::{gdk, gio, glib::translate::ToGlibPtr, prelude::*};
use plico_renderer::platform::{EmbeddedViewFocus, EmbeddedViewKey};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Weak, mpsc},
};
use webkit2gtk::WebViewExt;
use winit::window::Window;
use x11rb::{
    protocol::xproto::{ConnectionExt, InputFocus},
    rust_connection::RustConnection,
};

pub(super) struct TabExit {
    pub(super) key: EmbeddedViewKey,
    pub(super) sender: mpsc::Sender<EmbeddedViewFocus>,
    pub(super) window: Weak<dyn Window>,
}

pub(super) struct Keyboard {
    active: Rc<Cell<bool>>,
    pending: RefCell<Option<gio::Cancellable>>,
    connection: Rc<RustConnection>,
    parent: u32,
    xid: u32,
}

impl Keyboard {
    pub(super) fn new(
        browser: &webkit2gtk::WebView,
        connection: Rc<RustConnection>,
        parent: u32,
        xid: u32,
        exit: TabExit,
    ) -> Self {
        let active = Rc::new(Cell::new(false));
        let signal_active = active.clone();
        let signal_connection = connection.clone();
        browser.connect_local("focus", false, move |args| {
            let browser = args[0]
                .get::<webkit2gtk::WebView>()
                .expect("GTK focus sender");
            let direction = args[1]
                .get::<gtk::DirectionType>()
                .expect("GTK focus direction");
            let backwards = match direction {
                gtk::DirectionType::TabForward => false,
                gtk::DirectionType::TabBackward => true,
                _ => return Some(false.to_value()),
            };
            // GTK sends this when WebKit has exhausted the page's own stops.
            // An internal WebKit dialog has its own GTK child focus chain.
            if !signal_active.get() || browser.focus_child().is_some() {
                return Some(false.to_value());
            }
            if !owns_focus(&signal_connection, xid) {
                // GTK must not independently enter a page while the native
                // runtime owns the window's Tab sequence.
                return Some(true.to_value());
            }
            let focus = EmbeddedViewFocus {
                key: exit.key,
                backwards,
            };
            if set_focus(&signal_connection, parent)
                && exit.sender.send(focus).is_ok()
                && let Some(window) = exit.window.upgrade()
            {
                window.request_redraw();
            }
            Some(true.to_value())
        });
        Self {
            active,
            pending: RefCell::new(None),
            connection,
            parent,
            xid,
        }
    }

    pub(super) fn set_active(&self, active: bool) {
        let previously_active = self.active.replace(active);
        if previously_active && !active {
            self.cancel_entry();
            if owns_focus(&self.connection, self.xid) {
                set_focus(&self.connection, self.parent);
            }
        }
    }

    pub(super) fn enter(&self, browser: &webkit2gtk::WebView, backwards: bool) {
        if !self.active.get() || !owns_focus(&self.connection, self.parent) {
            return;
        }
        self.cancel_entry();
        // Set GTK's focus widget as well as the X11 focus. Unlike a regular
        // GTK top level, this child has no window manager to do the latter.
        browser.grab_focus();
        if !set_focus(&self.connection, self.xid) {
            return;
        }
        let pending = gio::Cancellable::new();
        *self.pending.borrow_mut() = Some(pending.clone());
        let active = self.active.clone();
        let target = browser.downgrade();
        let connection = self.connection.clone();
        let xid = self.xid;
        // Clear a DOM focus left by an earlier visit, then let WebKit handle
        // the directional Tab using its own focus order, including frames.
        browser.run_javascript_in_world(
            "document.activeElement?.blur()",
            "plico-host-focus",
            Some(&pending.clone()),
            move |_| {
                if !pending.is_cancelled()
                    && active.get()
                    && owns_focus(&connection, xid)
                    && let Some(target) = target.upgrade()
                {
                    send_tab(&target, backwards);
                }
            },
        );
    }

    fn cancel_entry(&self) {
        if let Some(pending) = self.pending.take() {
            pending.cancel();
        }
    }
}

fn owns_focus(connection: &RustConnection, owner: u32) -> bool {
    let Ok(request) = connection.get_input_focus() else {
        return false;
    };
    let Ok(reply) = request.reply() else {
        return false;
    };
    let mut target = reply.focus;
    while target > 1 {
        if target == owner {
            return true;
        }
        let Some(tree) = connection
            .query_tree(target)
            .ok()
            .and_then(|tree| tree.reply().ok())
        else {
            return false;
        };
        target = tree.parent;
    }
    false
}

fn set_focus(connection: &RustConnection, xid: u32) -> bool {
    connection
        .set_input_focus(InputFocus::PARENT, xid, 0u32)
        .ok()
        .is_some_and(|request| request.check().is_ok())
}

fn send_tab(browser: &webkit2gtk::WebView, backwards: bool) {
    let Some(window) = browser.window() else {
        return;
    };
    let display = window.display();
    let Some(keyboard) = display.default_seat().and_then(|seat| seat.keyboard()) else {
        return;
    };
    let tab = gdk::keys::constants::Tab;
    let Some(key) = gdk::Keymap::for_display(&display)
        .and_then(|map| map.entries_for_keyval(*tab).into_iter().next())
    else {
        return;
    };
    for kind in [gdk::EventType::KeyPress, gdk::EventType::KeyRelease] {
        let mut event = gdk::Event::new(kind);
        event.set_device(Some(&keyboard));
        event.set_source_device(Some(&keyboard));
        let native: *mut gdk::ffi::GdkEvent = event.to_glib_none().0;
        // SAFETY: GDK allocated the union as a key event above. The event owns
        // the window reference transferred here and frees it with gdk_event_free.
        unsafe {
            let raw = &mut *native.cast::<gdk::ffi::GdkEventKey>();
            raw.window = window.to_glib_full();
            raw.keyval = if backwards {
                *gdk::keys::constants::ISO_Left_Tab
            } else {
                *tab
            };
            raw.state = if backwards {
                gdk::ModifierType::SHIFT_MASK.bits()
            } else {
                0
            };
            raw.hardware_keycode = key.keycode() as u16;
            raw.group = key.group() as u8;
        }
        // Local GDK dispatch keeps the event scoped to the WebKit widget.
        browser.event(&event);
    }
}
