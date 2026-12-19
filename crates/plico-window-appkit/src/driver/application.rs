use super::*;
use objc2::{MainThreadOnly, define_class, msg_send, runtime::ProtocolObject};
use objc2_foundation::{NSArray, NSNotification, NSObject, NSObjectProtocol, NSURL};
use std::cell::{Cell, RefCell};

pub(super) struct State {
    wake: WakeCallback,
    displays_changed: Cell<bool>,
    events: RefCell<Vec<UiEvent>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind=MainThreadOnly]
    #[name = "PlicoApplicationDelegate"]
    #[ivars=State]
    pub(super) struct Application;
    unsafe impl NSObjectProtocol for Application {}
    unsafe impl NSApplicationDelegate for Application {
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _: &NSApplication, visible: bool) -> bool {
            self.push(UiEvent::Reopen { visible });
            false
        }
        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _: &NSApplication, urls: &NSArray<NSURL>) {
            let urls: Vec<_> = (0..urls.count())
                .filter_map(|i| {
                    urls.objectAtIndex(i)
                        .absoluteString()
                        .map(|s| s.to_string())
                })
                .collect();
            if !urls.is_empty() {
                self.push(UiEvent::OpenUrls(urls));
            }
        }
        #[unsafe(method(applicationDidChangeScreenParameters:))]
        fn screen_change(&self, _: &NSNotification) {
            self.ivars().displays_changed.set(true);
            (self.ivars().wake)();
        }
    }
);

impl Application {
    pub fn install(
        app: &NSApplication,
        mtm: MainThreadMarker,
        wake: WakeCallback,
    ) -> Option<Retained<Self>> {
        if app.delegate().is_some() {
            return None;
        }
        let obj = Self::alloc(mtm).set_ivars(State {
            wake,
            displays_changed: Cell::default(),
            events: RefCell::default(),
        });
        // SAFETY: the delegate has initialized ivars and an NSObject superclass.
        let delegate: Retained<Self> = unsafe { msg_send![super(obj), init] };
        // SAFETY: NSWorkspace posts these on the main thread. The delegate
        // implements this one-notification selector and unregisters on drop.
        unsafe {
            let center = NSWorkspace::sharedWorkspace().notificationCenter();
            for name in [
                NSWorkspaceDidWakeNotification,
                NSWorkspaceScreensDidWakeNotification,
            ] {
                center.addObserver_selector_name_object(
                    &delegate,
                    objc2::sel!(applicationDidChangeScreenParameters:),
                    Some(name),
                    None,
                );
            }
        }
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Some(delegate)
    }
    fn push(&self, event: UiEvent) {
        self.ivars().events.borrow_mut().push(event);
        (self.ivars().wake)();
    }
    pub fn drain(&self) -> Vec<UiEvent> {
        self.ivars().events.take()
    }
    pub fn changed(&self) -> bool {
        self.ivars().displays_changed.replace(false)
    }
}

impl Drop for Application {
    fn drop(&mut self) {
        // SAFETY: same observer and center as install(), still on main thread.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver(self);
        }
    }
}
