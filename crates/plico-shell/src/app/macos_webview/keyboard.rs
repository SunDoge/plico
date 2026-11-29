//! Bridges AppKit's key-view loop to the host's directional traversal.

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::Bool,
};
use objc2_app_kit::{NSSelectionDirection, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_web_kit::WKWebView;
use plico_renderer::platform::{EmbeddedViewFocus, EmbeddedViewKey};
use std::{
    cell::{Cell, RefCell},
    rc::Weak,
    sync::Weak as WindowWeak,
};
use winit::window::Window;

struct BoundaryState {
    focus: EmbeddedViewFocus,
    active: Cell<bool>,
    exits: Weak<RefCell<Vec<EmbeddedViewFocus>>>,
    window: WindowWeak<dyn Window>,
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[name = "PlicoWebViewKeyboardBoundary"]
    #[ivars = BoundaryState]
    struct Boundary;

    impl Boundary {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            self.ivars().active.get()
        }

        // A boundary is a key-view target with no painted or pointer surface.
        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, _: NSPoint) -> Option<Retained<NSView>> {
            None
        }

        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> Bool {
            let state = self.ivars();
            let Some(appkit_window) = self.window() else {
                return Bool::NO;
            };
            let direction = if state.focus.backwards {
                NSSelectionDirection::SelectingPrevious
            } else {
                NSSelectionDirection::SelectingNext
            };
            if !state.active.get() || appkit_window.keyViewSelectionDirection() != direction {
                return Bool::NO;
            }
            let (Some(exits), Some(window)) = (state.exits.upgrade(), state.window.upgrade()) else {
                return Bool::NO;
            };
            // AppKit is still changing first responder. Finish the handoff
            // outside its responder callback on the next event-loop turn.
            exits.borrow_mut().push(state.focus);
            window.request_redraw();
            Bool::YES
        }
    }
);

impl Boundary {
    fn new(
        focus: EmbeddedViewFocus,
        exits: Weak<RefCell<Vec<EmbeddedViewFocus>>>,
        window: WindowWeak<dyn Window>,
        mtm: MainThreadMarker,
    ) -> Retained<Self> {
        let this = mtm.alloc().set_ivars(BoundaryState {
            focus,
            active: Cell::new(false),
            exits,
            window,
        });
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(1., 1.));
        // SAFETY: The allocated NSView subclass is initialized on the main thread.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

pub(super) struct KeyLoop {
    before: Retained<Boundary>,
    after: Retained<Boundary>,
}

impl KeyLoop {
    pub(super) fn new(
        clip: &NSView,
        key: EmbeddedViewKey,
        exits: Weak<RefCell<Vec<EmbeddedViewFocus>>>,
        window: WindowWeak<dyn Window>,
        mtm: MainThreadMarker,
    ) -> Self {
        let before = Boundary::new(
            EmbeddedViewFocus {
                key,
                backwards: true,
            },
            exits.clone(),
            window.clone(),
            mtm,
        );
        let after = Boundary::new(
            EmbeddedViewFocus {
                key,
                backwards: false,
            },
            exits,
            window,
            mtm,
        );
        clip.addSubview(&before);
        clip.addSubview(&after);
        Self { before, after }
    }

    fn link(&self, browser: &WKWebView) {
        // SAFETY: Page owns the browser and boundaries and disconnects the
        // unretained links before hiding or releasing the page.
        unsafe {
            self.before.setNextKeyView(Some(browser));
            browser.setNextKeyView(Some(&self.after));
        }
    }

    pub(super) fn set_active(&self, browser: &WKWebView, active: bool) {
        let was_active = self.before.ivars().active.replace(active);
        self.after.ivars().active.set(active);
        if active {
            self.link(browser);
        } else if was_active {
            // SAFETY: Both endpoints are still owned by Page.
            unsafe {
                self.before.setNextKeyView(None);
                browser.setNextKeyView(None);
            }
        }
    }

    pub(super) fn enter(&self, browser: &WKWebView, backwards: bool) {
        if !self.before.ivars().active.get() {
            return;
        }
        let Some(window) = browser.window() else {
            return;
        };
        self.link(browser);
        if backwards {
            window.selectKeyViewPrecedingView(&self.after);
        } else {
            window.selectKeyViewFollowingView(&self.before);
        }
    }

    pub(super) fn is_at_exit(&self, surface: &NSView, backwards: bool) -> bool {
        let boundary = if backwards { &self.before } else { &self.after };
        surface
            .window()
            .and_then(|window| window.firstResponder())
            .and_then(|responder| responder.downcast::<Boundary>().ok())
            .is_some_and(|responder| std::ptr::eq(&*responder, &**boundary))
    }
}
