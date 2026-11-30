//! WebKitGTK children of a Plico X11 window.

mod keyboard;

use self::keyboard::{Keyboard, TabExit};
use super::{EmbeddedViewHost, ExtensionContext, WindowResourceKey, find_window_by_key};
use gtk::{cairo, gdk, glib, prelude::*};
use kurbo::{Point, Shape};
use plico_renderer::platform::{EmbeddedViewFocus, EmbeddedViewKey, EmbeddedViewPlacement};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
};
use webkit2gtk::WebViewExt;
use winit::window::Window;
use x11rb::{
    connection::Connection,
    protocol::{
        shape,
        xproto::{ClipOrdering, ConfigureWindowAux, ConnectionExt, Rectangle, StackMode},
    },
    rust_connection::RustConnection,
};

/// Errors attaching or controlling the Linux WebKitGTK host.
#[derive(Debug, snafu::Snafu)]
pub enum WebViewError {
    /// The underlying window or page is gone.
    #[snafu(display("the X11 window or browser page has closed"))]
    Closed,
    /// The window does not expose the X11 surface required by this backend.
    #[snafu(display("WebKitGTK embedding requires a transparent X11 window"))]
    WindowUnavailable,
    /// WebKitGTK or its X11 connection failed.
    #[snafu(display("WebKitGTK: {message}"))]
    Native {
        /// Diagnostic from the native host.
        message: String,
    },
}

type NativeResult<T> = Result<T, String>;

enum Navigation {
    Uri(String),
    Html(String, Option<String>),
}

enum Command {
    Create(u32, TabExit, mpsc::SyncSender<NativeResult<()>>),
    Focus(EmbeddedViewFocus),
    Navigate(EmbeddedViewKey, Navigation),
    Place(u32, Vec<EmbeddedViewPlacement>, f64, Vec<EmbeddedViewKey>),
    Close(EmbeddedViewKey),
    Destroy(u32, mpsc::SyncSender<()>),
}

#[derive(Clone)]
struct BrowserThread(glib::Sender<Command>);

impl BrowserThread {
    fn start() -> Result<Self, WebViewError> {
        static THREAD: OnceLock<NativeResult<BrowserThread>> = OnceLock::new();
        THREAD
            .get_or_init(|| {
                let (ready, startup) = mpsc::sync_channel(1);
                #[allow(deprecated)]
                let (sender, receiver) = glib::MainContext::channel(glib::Priority::DEFAULT);
                std::thread::Builder::new()
                    .name("plico-webkitgtk".into())
                    .spawn(move || {
                        gdk::set_allowed_backends("x11");
                        let result = gtk::init()
                            .map_err(|error| error.to_string())
                            .and_then(|()| NativeHost::new());
                        match result {
                            Ok(mut host) => {
                                receiver.attach(None, move |command| {
                                    host.handle(command);
                                    glib::ControlFlow::Continue
                                });
                                let _ = ready.send(Ok(()));
                                gtk::main();
                            }
                            Err(message) => {
                                let _ = ready.send(Err(message));
                            }
                        }
                    })
                    .map_err(|error| error.to_string())?;
                startup.recv().map_err(|error| error.to_string())??;
                Ok(Self(sender))
            })
            .clone()
            .map_err(|message| WebViewError::Native { message })
    }

    fn send(&self, command: Command) -> Result<(), WebViewError> {
        self.0.send(command).map_err(|_| WebViewError::Closed)
    }
}

struct NativeHost {
    display: gdk::Display,
    connection: Rc<RustConnection>,
    pages: HashMap<EmbeddedViewKey, NativePage>,
    context: Option<webkit2gtk::WebContext>,
}

impl NativeHost {
    fn new() -> NativeResult<Self> {
        let display = gdk::Display::default()
            .filter(|display| display.is::<gdkx11::X11Display>())
            .ok_or("GTK did not open an X11 display")?;
        let (connection, _) =
            x11rb::connect(Some(&display.name())).map_err(|error| error.to_string())?;
        shape::query_version(&connection)
            .map_err(|error| error.to_string())?
            .reply()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            display,
            connection: Rc::new(connection),
            pages: HashMap::new(),
            context: None,
        })
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Create(parent, exit, reply) => {
                let key = exit.key;
                let context = self.context.get_or_insert_with(webkit2gtk::WebContext::new);
                let result = NativePage::new(
                    &self.display,
                    self.connection.clone(),
                    parent,
                    context,
                    exit,
                )
                .map(|page| {
                    self.pages.insert(key, page);
                });
                let _ = reply.send(result);
            }
            Command::Focus(focus) => {
                if let Some(page) = self.pages.get(&focus.key) {
                    page.keyboard.enter(&page.browser, focus.backwards);
                }
            }
            Command::Navigate(key, target) => {
                if let Some(page) = self.pages.get(&key) {
                    match target {
                        Navigation::Uri(uri) => page.browser.load_uri(&uri),
                        Navigation::Html(html, base) => {
                            page.browser.load_html(&html, base.as_deref())
                        }
                    }
                }
            }
            Command::Place(parent, placements, scale, live) => {
                for (key, page) in self.pages.iter().filter(|(_, page)| page.parent == parent) {
                    if !placements.iter().any(|placement| placement.key == *key) {
                        page.keyboard.set_active(false);
                        page.window.hide();
                    }
                }
                for placement in &placements {
                    if let Some(page) = self.pages.get(&placement.key)
                        && let Err(error) = page.place(&self.connection, placement, scale)
                    {
                        tracing::warn!(%error, "WebKitGTK placement failed");
                    }
                }
                self.pages.retain(|key, page| {
                    page.parent != parent
                        || live.contains(key)
                        || placements.iter().any(|placement| placement.key == *key)
                });
                let _ = self.connection.flush();
            }
            Command::Close(key) => {
                if self
                    .pages
                    .get(&key)
                    .is_some_and(|page| !page.window.is_visible())
                {
                    self.pages.remove(&key);
                }
            }
            Command::Destroy(parent, reply) => {
                self.pages.retain(|_, page| page.parent != parent);
                if self.pages.is_empty() {
                    // Release the WebKit context on its owner thread, before
                    // process exit runs native global destructors.
                    self.context = None;
                }
                // The GTK display owns the native XIDs. Flush destruction
                // before allowing winit to drop their X11 parent.
                self.display.sync();
                let _ = reply.send(());
            }
        }
    }
}

struct NativePage {
    parent: u32,
    xid: u32,
    window: gtk::Window,
    browser: webkit2gtk::WebView,
    keyboard: Keyboard,
}

impl NativePage {
    fn new(
        display: &gdk::Display,
        connection: Rc<RustConnection>,
        parent: u32,
        context: &webkit2gtk::WebContext,
        exit: TabExit,
    ) -> NativeResult<Self> {
        let browser = webkit2gtk::WebView::with_context(context);
        browser.set_size_request(1, 1);
        browser.show();
        let window = gtk::Window::new(gtk::WindowType::Popup);
        window.set_title("Plico WebKitGTK");
        window.set_decorated(false);
        window.set_focus_on_map(false);
        window.add(&browser);
        window.realize();
        let native = window
            .window()
            .ok_or("GTK did not create a native window")?;
        let xid = native
            .downcast_ref::<gdkx11::X11Window>()
            .ok_or("GTK did not create an X11 window")?
            .xid() as u32;
        display.sync();
        connection
            .reparent_window(xid, parent, 0, 0)
            .map_err(|error| error.to_string())?
            .check()
            .map_err(|error| error.to_string())?;
        // X11 clicks arrive at GTK through the child shape. Give the
        // child the keyboard without changing the window manager's top level.
        browser.connect_button_press_event(move |_, event| {
            native.focus(event.time());
            glib::Propagation::Proceed
        });
        let keyboard = Keyboard::new(&browser, connection, parent, xid, exit);
        Ok(Self {
            parent,
            xid,
            window,
            browser,
            keyboard,
        })
    }

    fn place(
        &self,
        connection: &RustConnection,
        placement: &EmbeddedViewPlacement,
        scale: f64,
    ) -> NativeResult<()> {
        let px = |point: f64| (point * scale).round() as i32;
        let [left, top, right, bottom] = placement.frame.map(px);
        let width = (right - left).max(1);
        let height = (bottom - top).max(1);
        let rectangles = region(placement, scale, left, top, width, height);
        let input = if placement.interactive {
            rectangles.as_slice()
        } else {
            &[]
        };
        shape::rectangles(
            connection,
            shape::SO::SET,
            shape::SK::BOUNDING,
            ClipOrdering::UNSORTED,
            self.xid,
            0,
            0,
            &rectangles,
        )
        .map_err(|error| error.to_string())?;
        shape::rectangles(
            connection,
            shape::SO::SET,
            shape::SK::INPUT,
            ClipOrdering::UNSORTED,
            self.xid,
            0,
            0,
            input,
        )
        .map_err(|error| error.to_string())?;
        let gtk_scale = f64::from(self.window.scale_factor().max(1));
        let screen = gtk::prelude::WidgetExt::screen(&self.window);
        self.browser.set_zoom_level(page_zoom(
            f64::from(width),
            placement.layout_size[0],
            gtk_scale,
            screen.map_or(96., |screen| screen.resolution()),
        ));
        self.window.set_opacity(f64::from(placement.opacity));
        self.window.resize(
            (f64::from(width) / gtk_scale).ceil() as i32,
            (f64::from(height) / gtk_scale).ceil() as i32,
        );
        connection
            .configure_window(
                self.xid,
                &ConfigureWindowAux::new()
                    .x(left)
                    .y(top)
                    .width(width as u32)
                    .height(height as u32)
                    .stack_mode(StackMode::ABOVE),
            )
            .map_err(|error| error.to_string())?;
        if !self.window.is_visible() {
            // The requests above must reach the server before GTK maps its
            // child from a different connection.
            connection
                .get_input_focus()
                .map_err(|error| error.to_string())?
                .reply()
                .map_err(|error| error.to_string())?;
            self.window.show();
        }
        self.keyboard.set_active(placement.interactive);
        Ok(())
    }
}

impl Drop for NativePage {
    fn drop(&mut self) {
        self.keyboard.set_active(false);
        // SAFETY: GTK owns the child; it is unlinked on its GTK event thread.
        unsafe { self.window.destroy() };
    }
}

fn page_zoom(physical_width: f64, viewport_width: f64, gtk_scale: f64, font_dpi: f64) -> f64 {
    // WebKitGTK 2.46 applies the font DPI as whole-page scaling, independently
    // of GTK's integer backing scale and WebView::set_zoom_level.
    // SAFETY: These functions return the version of the already loaded WebKit library.
    let intrinsic = unsafe {
        (
            webkit2gtk::ffi::webkit_get_major_version(),
            webkit2gtk::ffi::webkit_get_minor_version(),
        )
    } >= (2, 46);
    let font_scale = if intrinsic && font_dpi.is_finite() && font_dpi > 0. {
        font_dpi / 96.
    } else {
        1.
    };
    physical_width / (viewport_width * gtk_scale * font_scale)
}

fn region(
    placement: &EmbeddedViewPlacement,
    scale: f64,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> Vec<Rectangle> {
    use super::embedded_views::{layout_point, view_outline};
    let clip = |rect: [f64; 4]| {
        let [left, top, right, bottom] = rect.map(|value| (value * scale).round() as i32);
        cairo::RectangleInt::new(
            left - x,
            top - y,
            (right - left).max(0),
            (bottom - top).max(0),
        )
    };
    let visible = clip(placement.clip);
    let left = visible.x().clamp(0, width);
    let top = visible.y().clamp(0, height);
    let right = (visible.x() + visible.width()).clamp(left, width);
    let bottom = (visible.y() + visible.height()).clamp(top, height);
    let bounds = cairo::RectangleInt::new(left, top, right - left, bottom - top);
    let result = cairo::Region::create_rectangle(&bounds);
    if placement.radii != [0.; 4] {
        let outline = view_outline(placement);
        let mut rows = Vec::new();
        for row in bounds.y()..bounds.y() + bounds.height() {
            let contains = |column| {
                outline.contains(layout_point(
                    placement,
                    Point::new(
                        (f64::from(x + column) + 0.5) / scale,
                        (f64::from(y + row) + 0.5) / scale,
                    ),
                ))
            };
            let mut left = bounds.x();
            let mut right = left + bounds.width();
            while left < right && !contains(left) {
                left += 1;
            }
            while left < right && !contains(right - 1) {
                right -= 1;
            }
            if left < right {
                rows.push(cairo::RectangleInt::new(left, row, right - left, 1));
            }
        }
        let _ = result.intersect(&cairo::Region::create_rectangles(&rows));
    }
    if placement.interactive {
        for cover in &placement.covers {
            let _ = result.subtract_rectangle(&clip(*cover));
        }
    }
    (0..result.num_rectangles())
        .map(|index| {
            let rect = result.rectangle(index);
            Rectangle {
                x: rect.x() as i16,
                y: rect.y() as i16,
                width: rect.width() as u16,
                height: rect.height() as u16,
            }
        })
        .collect()
}

struct State {
    thread: BrowserThread,
    parent: u32,
    window: Arc<dyn Window>,
    live: RefCell<Vec<EmbeddedViewKey>>,
    tab_out: mpsc::Sender<EmbeddedViewFocus>,
    tab_exits: mpsc::Receiver<EmbeddedViewFocus>,
}

impl State {
    fn request_frame(&self) {
        self.window.request_redraw();
    }
}

impl Drop for State {
    fn drop(&mut self) {
        let (reply, complete) = mpsc::sync_channel(1);
        if self
            .thread
            .send(Command::Destroy(self.parent, reply))
            .is_ok()
        {
            let _ = complete.recv();
        }
    }
}

struct Host(Rc<State>);

impl EmbeddedViewHost for Host {
    fn mounted_views(&self) -> Vec<EmbeddedViewKey> {
        self.0.live.borrow().clone()
    }

    fn supports_keyboard_navigation(&self) -> bool {
        true
    }

    fn enter_view(&mut self, focus: EmbeddedViewFocus) {
        let _ = self.0.thread.send(Command::Focus(focus));
    }

    fn take_tab_exits(&mut self) -> Vec<EmbeddedViewFocus> {
        self.0.tab_exits.try_iter().collect()
    }

    fn place_views(&mut self, placements: &[EmbeddedViewPlacement], scale: f64) {
        let _ = self.0.thread.send(Command::Place(
            self.0.parent,
            placements.to_vec(),
            scale,
            self.0.live.borrow().clone(),
        ));
    }
}

/// Browser resources owned by one Plico X11 window.
pub struct WebViews(Weak<State>);

impl WebViews {
    /// Attach WebKitGTK to a transparent window running under X11 or XWayland.
    pub fn attach(
        context: &mut ExtensionContext<'_>,
        key: WindowResourceKey,
    ) -> Result<Self, WebViewError> {
        let app =
            find_window_by_key(context.windows.values_mut(), key).ok_or(WebViewError::Closed)?;
        let shell = app.state.as_ref().ok_or(WebViewError::Closed)?;
        let window = shell.window();
        if !shell.renderer.supports_transparency() {
            return Err(WebViewError::WindowUnavailable);
        }
        let parent = match window
            .window_handle()
            .map_err(|_| WebViewError::Closed)?
            .as_raw()
        {
            RawWindowHandle::Xlib(handle) => handle.window as u32,
            RawWindowHandle::Xcb(handle) => handle.window.get(),
            _ => return Err(WebViewError::WindowUnavailable),
        };
        let (tab_out, tab_exits) = mpsc::channel();
        let state = Rc::new(State {
            thread: BrowserThread::start()?,
            parent,
            window: window.clone(),
            live: RefCell::default(),
            tab_out,
            tab_exits,
        });
        if !context.attach_embedded_view_host(key, Box::new(Host(state.clone()))) {
            return Err(WebViewError::WindowUnavailable);
        }
        Ok(Self(Rc::downgrade(&state)))
    }

    /// Allocate a persistent page for a `web_view` layout slot.
    pub fn create(&self) -> Result<WebView, WebViewError> {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let state = self.0.upgrade().ok_or(WebViewError::Closed)?;
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| WebViewError::Native {
                message: "resource keys exhausted".into(),
            })?;
        let key = EmbeddedViewKey::from_parts(id, 1).ok_or(WebViewError::Closed)?;
        let (reply, complete) = mpsc::sync_channel(1);
        let exit = TabExit {
            key,
            sender: state.tab_out.clone(),
            window: Arc::downgrade(&state.window),
        };
        state
            .thread
            .send(Command::Create(state.parent, exit, reply))?;
        complete
            .recv()
            .map_err(|_| WebViewError::Closed)?
            .map_err(|message| WebViewError::Native { message })?;
        state.live.borrow_mut().push(key);
        state.request_frame();
        Ok(WebView {
            state: self.0.clone(),
            key,
        })
    }
}

/// A persistent page. The host controls when the visible X11 child is mapped.
pub struct WebView {
    state: Weak<State>,
    key: EmbeddedViewKey,
}

impl WebView {
    /// Resource key passed to the layout.
    pub fn key(&self) -> EmbeddedViewKey {
        self.key
    }

    /// Navigate to a URL.
    pub fn load_url(&self, url: &url::Url) -> Result<(), WebViewError> {
        self.navigate(Navigation::Uri(url.to_string()))
    }

    /// Load HTML with an optional base URL for relative resources.
    pub fn load_html(&self, html: &str, base: Option<&url::Url>) -> Result<(), WebViewError> {
        self.navigate(Navigation::Html(html.into(), base.map(ToString::to_string)))
    }

    fn navigate(&self, navigation: Navigation) -> Result<(), WebViewError> {
        let state = self.state.upgrade().ok_or(WebViewError::Closed)?;
        state.thread.send(Command::Navigate(self.key, navigation))
    }

    /// Retire the page from accepted placements and release its browser.
    pub fn close(self) {
        if let Some(state) = self.state.upgrade() {
            state.live.borrow_mut().retain(|&key| key != self.key);
            let _ = state.thread.send(Command::Close(self.key));
            state.request_frame();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_shape_keeps_the_clip_corners_and_plico_occlusion() {
        let placement = EmbeddedViewPlacement {
            key: EmbeddedViewKey::from_parts(1, 1).unwrap(),
            frame: [10., 20., 110., 100.],
            clip: [10., 20., 100., 90.],
            layout_size: [100., 80.],
            radii: [16.; 4],
            corner_smoothing: 1.,
            covers: vec![[40., 50., 55., 70.]],
            opacity: 1.,
            interactive: true,
        };
        let rectangles = region(&placement, 2., 20, 40, 200, 160);
        let visible = |x, y| {
            rectangles.iter().any(|r| {
                let (left, top) = (i32::from(r.x), i32::from(r.y));
                (left..left + i32::from(r.width)).contains(&x)
                    && (top..top + i32::from(r.height)).contains(&y)
            })
        };
        assert!(visible(120, 70));
        assert!(!visible(1, 1));
        assert!(!visible(70, 70));
        assert!(!visible(185, 80));
        assert!(!visible(135, 145));
    }
}
