//! AppKit WebKit views below Plico's Metal content.
mod keyboard;

use self::keyboard::KeyLoop;
use super::embedded_views::{accepts_pointer, view_outline as outline};
use super::{EmbeddedViewHost, ExtensionContext, WindowResourceKey, find_window_by_key};
use kurbo::{PathEl, Point, Shape};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::{NSView, NSWindowOrderingMode};
use objc2_core_graphics::CGMutablePath;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSURL, NSURLRequest};
use objc2_quartz_core::{CAShapeLayer, CATransaction};
use objc2_web_kit::{WKWebView, WKWebViewConfiguration};
use plico_renderer::{
    PaintShape,
    platform::{EmbeddedViewFocus, EmbeddedViewKey, EmbeddedViewPlacement},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
    sync::{
        Arc, Weak as WindowWeak,
        atomic::{AtomicU32, Ordering},
    },
};
use winit::window::Window;

/// Errors creating, attaching or navigating an AppKit WebKit page.
#[derive(Debug, snafu::Snafu)]
pub enum WebViewError {
    #[snafu(display("this window has no live AppKit surface"))]
    /// The native content surface is unavailable.
    WindowUnavailable,
    #[snafu(display("the window already has an underlay host or cannot composite alpha"))]
    /// An underlay host is already attached or the surface is opaque.
    HostUnavailable,
    #[snafu(display("the AppKit window or web view has closed"))]
    /// The owning window or page has been destroyed.
    Closed,
    #[snafu(display("web view resource keys are exhausted"))]
    /// No more identifiers can be allocated.
    KeyExhausted,
    #[snafu(display("WebKit rejected the navigation request"))]
    /// WebKit declined the requested navigation.
    NavigationRejected,
}

struct Hit {
    placement: EmbeddedViewPlacement,
    outline: PaintShape,
    clip: Retained<NSView>,
}

#[derive(Default)]
struct PointerRouterState {
    hits: RefCell<Vec<Hit>>,
}

define_class!(
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[name = "PlicoWebViewPointerRouter"]
    #[ivars = PointerRouterState]
    struct PointerRouter;

    impl PointerRouter {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }

        #[unsafe(method_id(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> Option<Retained<NSView>> {
            // SAFETY: AppKit calls hitTest on the main thread. The router and
            // each browser clip have the same superview and hitTest coordinates.
            let parent = unsafe { self.superview() };
            let local = self.convertPoint_fromView(point, parent.as_deref());
            let p = Point::new(local.x, local.y);
            let clip = self.ivars().hits.borrow().iter().rev()
                .find(|hit| accepts_pointer(&hit.placement, &hit.outline, p))
                .map(|hit| hit.clip.clone());
            clip.and_then(|clip| clip.hitTest(point))
        }
    }
);

impl PointerRouter {
    fn new(frame: NSRect, mtm: MainThreadMarker) -> Retained<Self> {
        let this = mtm.alloc().set_ivars(PointerRouterState::default());
        // SAFETY: initWithFrame: is the documented initializer for NSView.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

struct Page {
    browser: Retained<WKWebView>,
    clip: Retained<NSView>,
    pane: Retained<NSView>,
    mask: Retained<CAShapeLayer>,
    keyboard: KeyLoop,
}

impl Page {
    fn new(
        key: EmbeddedViewKey,
        exits: Weak<RefCell<Vec<EmbeddedViewFocus>>>,
        window: WindowWeak<dyn Window>,
        mtm: MainThreadMarker,
    ) -> Self {
        let empty = NSRect::ZERO;
        // SAFETY: WebKit stores a copy of the new, default configuration.
        let browser = unsafe {
            WKWebView::initWithFrame_configuration(
                mtm.alloc(),
                empty,
                &WKWebViewConfiguration::new(mtm),
            )
        };
        let clip = NSView::initWithFrame(mtm.alloc(), empty);
        let pane = NSView::initWithFrame(mtm.alloc(), empty);
        clip.setWantsLayer(true);
        if let Some(layer) = clip.layer() {
            layer.setMasksToBounds(true);
        }
        pane.setWantsLayer(true);
        pane.addSubview(&browser);
        clip.addSubview(&pane);
        clip.setHidden(true);
        let keyboard = KeyLoop::new(&clip, key, exits, window, mtm);
        Self {
            browser,
            clip,
            pane,
            mask: CAShapeLayer::new(),
            keyboard,
        }
    }

    fn place(&self, frame: NSRect, placement: &EmbeddedViewPlacement, outline: &PaintShape) {
        let [left, _, _, bottom] = placement.clip;
        let [x0, y0, x1, y1] = placement.frame;
        let [width, height] = placement.layout_size;
        self.clip.setFrame(frame);
        // The browser clip and pane use AppKit's bottom-left coordinates.
        // The pointer router converts the top-left clip into its parent view.
        self.pane
            .setFrame(ns_rect(x0 - left, bottom - y1, x1 - x0, y1 - y0));
        self.pane.setBoundsSize(NSSize::new(width, height));
        self.browser.setFrame(ns_rect(0., 0., width, height));
        if let Some(layer) = self.pane.layer() {
            if placement.radii == [0.; 4] {
                // SAFETY: Removing our mask does not change the layer hierarchy.
                unsafe { layer.setMask(None) };
            } else {
                let path = CGMutablePath::new();
                let bounds = layer.bounds();
                let point = |p: Point| {
                    let p = self
                        .pane
                        .convertPointToLayer(NSPoint::new(p.x, height - p.y));
                    (p.x - bounds.origin.x, p.y - bounds.origin.y)
                };
                for element in outline.path_elements(0.1) {
                    // SAFETY: Each operation uses the owned path and a null transform.
                    unsafe {
                        let path = Some(&*path);
                        let m = std::ptr::null();
                        match element {
                            PathEl::MoveTo(p) => {
                                let (x, y) = point(p);
                                CGMutablePath::move_to_point(path, m, x, y);
                            }
                            PathEl::LineTo(p) => {
                                let (x, y) = point(p);
                                CGMutablePath::add_line_to_point(path, m, x, y);
                            }
                            PathEl::QuadTo(a, p) => {
                                let (ax, ay) = point(a);
                                let (x, y) = point(p);
                                CGMutablePath::add_quad_curve_to_point(path, m, ax, ay, x, y);
                            }
                            PathEl::CurveTo(a, b, p) => {
                                let (ax, ay) = point(a);
                                let (bx, by) = point(b);
                                let (x, y) = point(p);
                                CGMutablePath::add_curve_to_point(path, m, ax, ay, bx, by, x, y);
                            }
                            PathEl::ClosePath => CGMutablePath::close_subpath(path),
                        }
                    }
                }
                self.mask.setFrame(bounds);
                self.mask.setPath(Some(&path));
                // SAFETY: The mask belongs to this pane and has no superlayer.
                unsafe { layer.setMask(Some(&self.mask)) };
            }
        }
        self.clip.setAlphaValue(f64::from(placement.opacity));
        self.clip.setHidden(false);
        self.keyboard
            .set_active(&self.browser, placement.interactive);
    }

    fn relinquish_focus(&self, surface: &NSView) -> bool {
        let Some(window) = surface.window() else {
            return false;
        };
        window
            .firstResponder()
            .and_then(|responder| responder.downcast::<NSView>().ok())
            .is_some_and(|view| view.isDescendantOf(&self.clip))
            && window.makeFirstResponder(Some(surface))
    }

    fn hide(&self, surface: &NSView) {
        self.keyboard.set_active(&self.browser, false);
        self.relinquish_focus(surface);
        self.clip.setHidden(true);
    }
}

fn ns_rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

struct State {
    surface: Retained<NSView>,
    router: Option<Retained<PointerRouter>>,
    window: WindowWeak<dyn Window>,
    pages: HashMap<EmbeddedViewKey, Page>,
    mounted: Vec<EmbeddedViewKey>,
    tab_exits: Rc<RefCell<Vec<EmbeddedViewFocus>>>,
}

impl State {
    fn install_router(&mut self, mtm: MainThreadMarker) -> Result<(), WebViewError> {
        if self.router.is_some() {
            return Ok(());
        }
        // SAFETY: Both views are owned by the same live AppKit hierarchy.
        let parent = unsafe { self.surface.superview() }.ok_or(WebViewError::Closed)?;
        let router = PointerRouter::new(self.surface.frame(), mtm);
        router.setAutoresizingMask(self.surface.autoresizingMask());
        // A paint-free overlay routes only the page's exposed region.
        parent.addSubview_positioned_relativeTo(
            &router,
            NSWindowOrderingMode::Above,
            Some(&self.surface),
        );
        self.router = Some(router);
        Ok(())
    }

    fn request_redraw(&self) {
        if let Some(window) = self.window.upgrade() {
            window.request_redraw();
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(router) = &self.router {
            router.removeFromSuperview();
        }
        for page in self.pages.values() {
            page.hide(&self.surface);
            page.clip.removeFromSuperview();
        }
    }
}

struct Host(Rc<RefCell<State>>);

impl EmbeddedViewHost for Host {
    fn mounted_views(&self) -> Vec<EmbeddedViewKey> {
        self.0.borrow().mounted.clone()
    }

    fn supports_keyboard_navigation(&self) -> bool {
        true
    }

    fn enter_view(&mut self, focus: EmbeddedViewFocus) {
        let state = self.0.borrow();
        if let Some(page) = state.pages.get(&focus.key) {
            page.keyboard.enter(&page.browser, focus.backwards);
        }
    }

    fn take_tab_exits(&mut self) -> Vec<EmbeddedViewFocus> {
        let state = self.0.borrow();
        let mut exits = std::mem::take(&mut *state.tab_exits.borrow_mut());
        exits.retain(|focus| {
            let Some(page) = state.pages.get(&focus.key) else {
                return false;
            };
            if !page.keyboard.is_at_exit(&state.surface, focus.backwards) {
                return false;
            }
            page.relinquish_focus(&state.surface)
        });
        exits
    }

    fn place_views(&mut self, placements: &[EmbeddedViewPlacement], _: f64) {
        let mut state = self.0.borrow_mut();
        let Some(router) = state.router.clone() else {
            return;
        };
        // SAFETY: The retained surface is associated with this live AppKit window.
        let Some(parent) = (unsafe { state.surface.superview() }) else {
            return;
        };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        // SAFETY: The retained router is an NSView on the AppKit main thread.
        let router_parent = unsafe { router.superview() };
        if !router_parent.is_some_and(|view| std::ptr::eq(&*view, &*parent)) {
            parent.addSubview_positioned_relativeTo(
                &router,
                NSWindowOrderingMode::Above,
                Some(&state.surface),
            );
        }
        router.setFrame(state.surface.frame());
        let mut hits = Vec::with_capacity(placements.len());
        for placement in placements {
            if let Some(page) = state.pages.get(&placement.key) {
                let outline = outline(placement);
                // AppKit orders an existing subview again when it is added
                // with a relative view. Put each successive page above the last.
                parent.addSubview_positioned_relativeTo(
                    &page.clip,
                    NSWindowOrderingMode::Below,
                    Some(&state.surface),
                );
                let [x0, y0, x1, y1] = placement.clip;
                let frame =
                    router.convertRect_toView(ns_rect(x0, y0, x1 - x0, y1 - y0), Some(&parent));
                page.place(frame, placement, &outline);
                if !placement.interactive {
                    page.relinquish_focus(&state.surface);
                }
                hits.push(Hit {
                    placement: placement.clone(),
                    outline,
                    clip: page.clip.clone(),
                });
            }
        }
        let mut retired = Vec::new();
        for (key, page) in &state.pages {
            if !placements.iter().any(|placement| placement.key == *key) {
                page.hide(&state.surface);
                if !state.mounted.contains(key) {
                    page.clip.removeFromSuperview();
                    retired.push(*key);
                }
            }
        }
        for key in retired {
            state.pages.remove(&key);
        }
        *router.ivars().hits.borrow_mut() = hits;
        CATransaction::commit();
    }
}

/// Access to the system WebKit views owned by one AppKit window.
pub struct WebViews(Weak<RefCell<State>>);

impl WebViews {
    /// Install the WebKit host for a window opened with an alpha-capable surface.
    pub fn attach(
        context: &mut ExtensionContext<'_>,
        key: WindowResourceKey,
    ) -> Result<Self, WebViewError> {
        let app = find_window_by_key(context.windows.values_mut(), key)
            .ok_or(WebViewError::WindowUnavailable)?;
        let window = app
            .state
            .as_ref()
            .ok_or(WebViewError::WindowUnavailable)?
            .window();
        let RawWindowHandle::AppKit(handle) = window
            .window_handle()
            .map_err(|_| WebViewError::WindowUnavailable)?
            .as_raw()
        else {
            return Err(WebViewError::WindowUnavailable);
        };
        // SAFETY: The handle names the live NSView owned by the window on the
        // AppKit main thread. The host retains it until it removes its siblings.
        let surface = unsafe { Retained::retain(handle.ns_view.cast::<NSView>().as_ptr()) }
            .ok_or(WebViewError::WindowUnavailable)?;
        let state = Rc::new(RefCell::new(State {
            surface,
            router: None,
            window: Arc::downgrade(window),
            pages: HashMap::new(),
            mounted: Vec::new(),
            tab_exits: Rc::default(),
        }));
        if !context.attach_embedded_view_host(key, Box::new(Host(state.clone()))) {
            return Err(WebViewError::HostUnavailable);
        }
        Ok(Self(Rc::downgrade(&state)))
    }

    /// Create a persistent WKWebView. Declare its key in the intended layout slot.
    pub fn create(&self) -> Result<WebView, WebViewError> {
        static NEXT_KEY: AtomicU32 = AtomicU32::new(1);
        let state = self.0.upgrade().ok_or(WebViewError::Closed)?;
        let mut host = state.borrow_mut();
        let mtm = MainThreadMarker::new().ok_or(WebViewError::WindowUnavailable)?;
        host.install_router(mtm)?;
        let id = NEXT_KEY
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| WebViewError::KeyExhausted)?;
        let key = EmbeddedViewKey::from_parts(id, 1).ok_or(WebViewError::KeyExhausted)?;
        let page = Page::new(
            key,
            Rc::downgrade(&host.tab_exits),
            host.window.clone(),
            mtm,
        );
        host.pages.insert(key, page);
        host.mounted.push(key);
        host.request_redraw();
        Ok(WebView {
            state: self.0.clone(),
            key,
        })
    }
}

/// A retained WebKit page. The owning window controls its placement and lifetime.
pub struct WebView {
    state: Weak<RefCell<State>>,
    key: EmbeddedViewKey,
}

impl WebView {
    /// Stable key for the embedded layout slot.
    pub fn key(&self) -> EmbeddedViewKey {
        self.key
    }

    /// Load HTML in WebKit. An optional base URL resolves relative resources.
    pub fn load_html(&self, html: &str, base: Option<&url::Url>) -> Result<(), WebViewError> {
        let page = self.browser()?;
        let base = base.map(native_url).transpose()?;
        // SAFETY: The method receives owned Objective-C string/URL objects.
        unsafe { page.loadHTMLString_baseURL(&NSString::from_str(html), base.as_deref()) }
            .map(|_| ())
            .ok_or(WebViewError::NavigationRejected)
    }

    /// Navigate to a URL using the window's WebKit session.
    pub fn load_url(&self, url: &url::Url) -> Result<(), WebViewError> {
        let page = self.browser()?;
        let url = native_url(url)?;
        let request = NSURLRequest::requestWithURL(&url);
        // SAFETY: The request is initialized and lives through the call.
        unsafe { page.loadRequest(&request) }
            .map(|_| ())
            .ok_or(WebViewError::NavigationRejected)
    }

    /// Close the page after the window retires its last accepted placement.
    pub fn close(self) {
        if let Some(state) = self.state.upgrade() {
            let mut state = state.borrow_mut();
            state.mounted.retain(|key| *key != self.key);
            if state
                .pages
                .get(&self.key)
                .is_some_and(|page| page.clip.isHidden())
                && let Some(page) = state.pages.remove(&self.key)
            {
                page.clip.removeFromSuperview();
            }
            state.request_redraw();
        }
    }

    fn browser(&self) -> Result<Retained<WKWebView>, WebViewError> {
        let state = self.state.upgrade().ok_or(WebViewError::Closed)?;
        let state = state.borrow();
        state
            .pages
            .get(&self.key)
            .map(|page| page.browser.clone())
            .ok_or(WebViewError::Closed)
    }
}

fn native_url(url: &url::Url) -> Result<Retained<NSURL>, WebViewError> {
    NSURL::URLWithString(&NSString::from_str(url.as_str())).ok_or(WebViewError::NavigationRejected)
}
