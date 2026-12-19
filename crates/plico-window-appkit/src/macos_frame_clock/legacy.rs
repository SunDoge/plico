//! Before macOS 14 there is no NSView display link. Share one CoreVideo
//! source per monitor, with all view state and teardown on the main thread.
use super::*;
use objc2_foundation::{NSNumber, NSString};
use std::{cell::RefCell, collections::HashMap, ffi::c_void, ptr::NonNull, rc::Weak};

type Link = NonNull<c_void>;
type Callback =
    extern "C" fn(Link, *const c_void, *const c_void, u64, *mut u64, *mut c_void) -> i32;
#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    fn CVDisplayLinkCreateWithCGDisplay(display: u32, out: *mut Option<Link>) -> i32;
    fn CVDisplayLinkSetOutputCallback(link: Link, callback: Callback, context: *mut c_void) -> i32;
    fn CVDisplayLinkStart(link: Link) -> i32;
    fn CVDisplayLinkStop(link: Link) -> i32;
    fn CVDisplayLinkRelease(link: Link);
}
thread_local! {
    static DISPLAYS:RefCell<HashMap<u32,Weak<Display>>>=RefCell::default();
    static SERIAL:Cell<usize>=const {Cell::new(0)};
}
pub(crate) fn reset() {
    DISPLAYS.with_borrow_mut(|m| m.clear());
}

pub(super) struct Display {
    link: Link,
    serial: usize,
    active: Cell<bool>,
    clients: RefCell<Vec<Weak<State>>>,
}

// Pass a generation number, never a pointer to UI state. Late callbacks
// queued before unplug/release cannot touch a new link for the same screen.
extern "C" fn tick(
    _: Link,
    _: *const c_void,
    _: *const c_void,
    _: u64,
    _: *mut u64,
    context: *mut c_void,
) -> i32 {
    let serial = context as usize;
    let now = Instant::now();
    dispatch2::DispatchQueue::main().exec_async(move || {
        let display = DISPLAYS.with_borrow(|m| {
            m.values()
                .filter_map(Weak::upgrade)
                .find(|d| d.serial == serial)
        });
        if let Some(display) = display {
            display.pulse(now);
        }
    });
    0
}

impl Display {
    pub(super) fn subscribe(view: &NSView, state: &Rc<State>) -> Option<Rc<Self>> {
        let screen = view.window()?.screen()?;
        let value = screen
            .deviceDescription()
            .objectForKey(&NSString::from_str("NSScreenNumber"))?;
        let id = value.downcast_ref::<NSNumber>()?.unsignedIntValue();
        if id == 0 {
            return None;
        }
        let hz = screen.maximumFramesPerSecond();
        if hz > 0 {
            state.refresh.set(Duration::from_secs_f64(1. / hz as f64));
        }
        let display = DISPLAYS.with_borrow_mut(|map| {
            if let Some(existing) = map.get(&id).and_then(Weak::upgrade) {
                return Some(existing);
            }
            let mut link = None;
            // SAFETY: CoreVideo writes an owned link into the nullable out
            // pointer. Callback context is a non-dereferenced integer token.
            unsafe {
                if CVDisplayLinkCreateWithCGDisplay(id, &mut link) != 0 {
                    return None;
                }
                let serial = SERIAL.get().wrapping_add(1);
                SERIAL.set(serial);
                let display = Rc::new(Self {
                    link: link?,
                    serial,
                    active: Cell::default(),
                    clients: RefCell::default(),
                });
                if CVDisplayLinkSetOutputCallback(display.link, tick, serial as *mut c_void) != 0 {
                    return None;
                }
                map.insert(id, Rc::downgrade(&display));
                Some(display)
            }
        })?;
        let mut clients = display.clients.borrow_mut();
        clients.retain(|c| c.strong_count() > 0);
        clients.push(Rc::downgrade(state));
        drop(clients);
        Some(display)
    }
    pub(super) fn start(&self) -> bool {
        // SAFETY: the link is owned by this main-thread display.
        if !self.active.get() {
            self.active
                .set(unsafe { CVDisplayLinkStart(self.link) } == 0);
        }
        self.active.get()
    }
    fn pulse(&self, now: Instant) {
        let mut requested = false;
        for state in self.clients.borrow().iter().filter_map(Weak::upgrade) {
            if state.pacer.tick() == Tick::Ready {
                requested = true;
                state.tick_id.set(state.tick_id.get().wrapping_add(1));
                state.tick_time.set(Some(now));
                (state.wake)();
            }
        }
        if !requested {
            self.stop();
        }
    }
    fn stop(&self) {
        if self.active.replace(false) {
            // SAFETY: main-thread stop, never called from the output callback.
            unsafe {
                CVDisplayLinkStop(self.link);
            }
        }
    }
}
impl Drop for Display {
    fn drop(&mut self) {
        self.stop();
        // SAFETY: release the single reference from CreateWithCGDisplay.
        unsafe {
            CVDisplayLinkRelease(self.link);
        }
    }
}
