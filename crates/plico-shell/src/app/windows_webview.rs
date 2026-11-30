//! WebView2 composition controllers under Plico's transparent DX12 swapchain.

mod input;

use self::input::Mouse;
use super::{EmbeddedViewHost, ExtensionContext, WindowResourceKey, find_window_by_key};
use plico_renderer::{
    Modifiers,
    platform::{EmbeddedViewFocus, EmbeddedViewKey, EmbeddedViewPlacement},
};
use plico_wgpu::WindowsUnderlay;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::RefCell,
    collections::HashMap,
    os::windows::ffi::OsStrExt,
    path::Path,
    rc::{Rc, Weak},
    sync::{
        Arc, Weak as WindowWeak,
        atomic::{AtomicU32, Ordering},
    },
};
use webview2_com::{
    CreateCoreWebView2CompositionControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, CursorChangedEventHandler,
    Microsoft::Web::WebView2::Win32::*, MoveFocusRequestedEventHandler,
};
use windows::{
    Win32::{
        Foundation::{E_POINTER, HWND, RECT},
        Graphics::DirectComposition::{
            IDCompositionEffectGroup, IDCompositionRectangleClip, IDCompositionVisual,
        },
        System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
    },
    core::{HSTRING, Interface, PCWSTR},
};
use windows_numerics::Matrix3x2;
use winit::{cursor::CursorIcon, event::WindowEvent, window::Window};

/// Errors initializing, creating or navigating a WebView2 resource.
#[derive(Debug, snafu::Snafu)]
pub enum WebViewError {
    /// An alpha-capable window with a DirectComposition UI surface is required.
    #[snafu(display("the window has no usable DirectComposition underlay"))]
    WindowUnavailable,
    /// The owner or page has closed.
    #[snafu(display("the window or page has closed"))]
    Closed,
    /// Resource IDs are exhausted.
    #[snafu(display("web view resource keys are exhausted"))]
    KeyExhausted,
    /// Initialization failed asynchronously.
    #[snafu(display("WebView2 initialization failed: {message}"))]
    Initialization {
        /// Diagnostic from the WebView2 runtime.
        message: String,
    },
    /// A native operation returned an HRESULT error.
    #[snafu(display("WebView2: {source}"))]
    Native {
        /// Error returned by the native API.
        source: windows::core::Error,
    },
}

impl From<windows::core::Error> for WebViewError {
    fn from(source: windows::core::Error) -> Self {
        Self::Native { source }
    }
}

struct Apartment;

impl Apartment {
    fn new() -> Result<Self, WebViewError> {
        // SAFETY: The event loop is the owning Win32 UI thread.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: Balance the successful initialization on this same thread.
        unsafe { CoUninitialize() }
    }
}

enum Navigation {
    Url(HSTRING),
    Html(HSTRING),
}

enum Message {
    Environment(windows::core::Result<Option<ICoreWebView2Environment>>),
    Controller(
        EmbeddedViewKey,
        windows::core::Result<Option<ICoreWebView2CompositionController>>,
    ),
}

struct NativePage {
    composition: ICoreWebView2CompositionController,
    cursor_token: i64,
    focus_token: i64,
    controller: ICoreWebView2Controller,
    browser: ICoreWebView2,
    clip_visual: IDCompositionVisual,
    body_visual: IDCompositionVisual,
    display_clip: IDCompositionRectangleClip,
    rounded_clip: IDCompositionRectangleClip,
    opacity: IDCompositionEffectGroup,
    shown: bool,
}

impl NativePage {
    fn new(
        plane: &WindowsUnderlay,
        composition: ICoreWebView2CompositionController,
        key: EmbeddedViewKey,
        tab_exits: Weak<RefCell<Vec<EmbeddedViewFocus>>>,
        window: WindowWeak<dyn Window>,
    ) -> windows::core::Result<Self> {
        // SAFETY: WebView2 and the visual tree belong to the current UI thread.
        unsafe {
            let controller = composition.cast::<ICoreWebView2Controller>()?;
            let browser = controller.CoreWebView2()?;
            let clip_visual = plane.device.CreateVisual()?;
            let body_visual = plane.device.CreateVisual()?;
            let display_clip = plane.device.CreateRectangleClip()?;
            let rounded_clip = plane.device.CreateRectangleClip()?;
            let opacity = plane.device.CreateEffectGroup()?;
            clip_visual.AddVisual(&body_visual, true, None::<&IDCompositionVisual>)?;
            clip_visual.SetClip(&display_clip)?;
            body_visual.SetClip(&rounded_clip)?;
            clip_visual.SetEffect(&opacity)?;
            composition.SetRootVisualTarget(&body_visual)?;
            controller.SetIsVisible(false)?;
            let focus_window = window.clone();
            let focus_requested =
                MoveFocusRequestedEventHandler::create(Box::new(move |_, args| {
                    let (Some(args), Some(exits), Some(window)) =
                        (args, tab_exits.upgrade(), focus_window.upgrade())
                    else {
                        return Ok(());
                    };
                    let mut reason = COREWEBVIEW2_MOVE_FOCUS_REASON::default();
                    args.Reason(&mut reason)?;
                    if matches!(
                        reason,
                        COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT
                            | COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS
                    ) {
                        args.SetHandled(true)?;
                        let exit = EmbeddedViewFocus {
                            key,
                            backwards: reason == COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS,
                        };
                        let mut exits = exits.borrow_mut();
                        if exits.last() != Some(&exit) {
                            exits.push(exit);
                        }
                        window.request_redraw();
                    }
                    Ok(())
                }));
            let mut focus_token = 0;
            controller.add_MoveFocusRequested(&focus_requested, &mut focus_token)?;
            let changed = CursorChangedEventHandler::create(Box::new(move |_, _| {
                if let Some(window) = window.upgrade() {
                    window.request_redraw();
                }
                Ok(())
            }));
            let mut cursor_token = 0;
            if let Err(error) = composition.add_CursorChanged(&changed, &mut cursor_token) {
                let _ = controller.remove_MoveFocusRequested(focus_token);
                return Err(error);
            }
            Ok(Self {
                composition,
                cursor_token,
                focus_token,
                controller,
                browser,
                clip_visual,
                body_visual,
                display_clip,
                rounded_clip,
                opacity,
                shown: false,
            })
        }
    }

    fn cursor(&self) -> CursorIcon {
        let mut id = 0;
        // SAFETY: The controller and output buffer are live on the window thread.
        let _ = unsafe { self.composition.SystemCursorId(&mut id) };
        match id {
            32513 => CursorIcon::Text,
            32514 => CursorIcon::Wait,
            32515 => CursorIcon::Crosshair,
            32642 => CursorIcon::NwseResize,
            32643 => CursorIcon::NeswResize,
            32644 => CursorIcon::EwResize,
            32645 => CursorIcon::NsResize,
            32646 => CursorIcon::Move,
            32648 => CursorIcon::NotAllowed,
            32649 => CursorIcon::Pointer,
            32650 => CursorIcon::Progress,
            32651 => CursorIcon::Help,
            _ => CursorIcon::Default,
        }
    }

    fn navigate(&self, navigation: &Navigation) -> windows::core::Result<()> {
        // SAFETY: All calls happen on the controller's owning UI thread.
        unsafe {
            match navigation {
                Navigation::Url(url) => self.browser.Navigate(url),
                Navigation::Html(html) => self.browser.NavigateToString(html),
            }
        }
    }

    fn place(&mut self, p: &EmbeddedViewPlacement, scale: f64) -> windows::core::Result<()> {
        let px = |v: f64| (v * scale) as f32;
        let [x0, y0, x1, y1] = p.frame;
        let [cx0, cy0, cx1, cy1] = p.clip;
        let [width, height] = p.layout_size.map(|side| px(side).round().max(1.));
        let layout_x = px(x0).round() as i32;
        let layout_y = px(y0).round() as i32;
        let bounds = RECT {
            left: layout_x,
            top: layout_y,
            right: layout_x.saturating_add(width as i32),
            bottom: layout_y.saturating_add(height as i32),
        };
        let matrix = Matrix3x2 {
            M11: px(x1 - x0) / width,
            M12: 0.,
            M21: 0.,
            M22: px(y1 - y0) / height,
            M31: px(x0 - cx0),
            M32: px(y0 - cy0),
        };
        let [tl, tr, br, bl] = p.radii.map(px);
        // SAFETY: The matrix lives through SetTransform2 and all COM resources
        // belong to this window's UI thread and composition device.
        unsafe {
            self.clip_visual.SetOffsetX2(px(cx0))?;
            self.clip_visual.SetOffsetY2(px(cy0))?;
            self.display_clip.SetRight2(px(cx1 - cx0))?;
            self.display_clip.SetBottom2(px(cy1 - cy0))?;
            self.body_visual.SetTransform2(&matrix)?;
            self.rounded_clip.SetRight2(width)?;
            self.rounded_clip.SetBottom2(height)?;
            self.rounded_clip.SetTopLeftRadiusX2(tl)?;
            self.rounded_clip.SetTopLeftRadiusY2(tl)?;
            self.rounded_clip.SetTopRightRadiusX2(tr)?;
            self.rounded_clip.SetTopRightRadiusY2(tr)?;
            self.rounded_clip.SetBottomRightRadiusX2(br)?;
            self.rounded_clip.SetBottomRightRadiusY2(br)?;
            self.rounded_clip.SetBottomLeftRadiusX2(bl)?;
            self.rounded_clip.SetBottomLeftRadiusY2(bl)?;
            self.opacity.SetOpacity2(p.opacity)?;
            self.controller.SetBounds(bounds)?;
            if !self.shown {
                self.controller.SetIsVisible(true)?;
                self.shown = true;
            }
        }
        Ok(())
    }

    fn hide(&mut self) -> windows::core::Result<()> {
        if self.shown {
            // SAFETY: The controller is still live on its owning thread.
            unsafe { self.controller.SetIsVisible(false)? };
            self.shown = false;
        }
        Ok(())
    }
}

impl Drop for NativePage {
    fn drop(&mut self) {
        // SAFETY: The host drops the controller before leaving its COM apartment.
        unsafe {
            let _ = self.composition.remove_CursorChanged(self.cursor_token);
            let _ = self.controller.remove_MoveFocusRequested(self.focus_token);
            let _ = self.controller.Close();
        }
    }
}

#[derive(Default)]
struct Page {
    creating: bool,
    native: Option<NativePage>,
    navigation: Option<Navigation>,
    failure: Option<String>,
}

struct State {
    hwnd: HWND,
    window: WindowWeak<dyn Window>,
    plane: WindowsUnderlay,
    messages: Rc<RefCell<Vec<Message>>>,
    environment: Option<ICoreWebView2Environment3>,
    environment_error: Option<String>,
    pages: HashMap<EmbeddedViewKey, Page>,
    order: Vec<EmbeddedViewKey>,
    mouse: Mouse,
    tab_exits: Rc<RefCell<Vec<EmbeddedViewFocus>>>,
    _apartment: Apartment,
}

impl State {
    fn request_redraw(&self) {
        if let Some(window) = self.window.upgrade() {
            window.request_redraw();
        }
    }

    fn set_environment(&self, data_directory: &Path) -> windows::core::Result<()> {
        let data_directory: Vec<u16> = data_directory
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect();
        let queue = Rc::downgrade(&self.messages);
        let window = self.window.clone();
        let done = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |result, environment| {
                enqueue(
                    &queue,
                    &window,
                    Message::Environment(result.map(|()| environment)),
                );
                Ok(())
            },
        ));
        // SAFETY: The options and path live through the loader call. COM retains
        // the callback and invokes it in the creating apartment.
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(data_directory.as_ptr()),
                None::<&ICoreWebView2EnvironmentOptions>,
                &done,
            )
        }
    }

    fn start_page(&mut self, key: EmbeddedViewKey) {
        let page = self.pages.get_mut(&key).expect("live page");
        if page.creating || page.native.is_some() || page.failure.is_some() {
            return;
        }
        if let Some(error) = &self.environment_error {
            page.failure = Some(error.clone());
            return;
        }
        let Some(environment) = &self.environment else {
            return;
        };
        let queue = Rc::downgrade(&self.messages);
        let window = self.window.clone();
        let done = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(
            move |result, controller| {
                enqueue(
                    &queue,
                    &window,
                    Message::Controller(key, result.map(|()| controller)),
                );
                Ok(())
            },
        ));
        // SAFETY: The controller is created on the live HWND's COM apartment.
        match unsafe { environment.CreateCoreWebView2CompositionController(self.hwnd, &done) } {
            Ok(()) => page.creating = true,
            Err(error) => page.failure = Some(error.to_string()),
        }
    }

    fn poll(&mut self) {
        let messages = std::mem::take(&mut *self.messages.borrow_mut());
        for message in messages {
            match message {
                Message::Environment(result) => match result.and_then(|env| {
                    env.ok_or_else(|| {
                        windows::core::Error::new(E_POINTER, "WebView2 returned no environment")
                    })
                    .and_then(|env| env.cast())
                }) {
                    Ok(environment) => self.environment = Some(environment),
                    Err(error) => self.environment_error = Some(error.to_string()),
                },
                Message::Controller(key, result) => {
                    let Some(page) = self.pages.get_mut(&key) else {
                        close_unused_controller(result);
                        continue;
                    };
                    page.creating = false;
                    let native = result
                        .and_then(|controller| {
                            controller.ok_or_else(|| {
                                windows::core::Error::new(
                                    E_POINTER,
                                    "WebView2 returned no controller",
                                )
                            })
                        })
                        .and_then(|controller| {
                            let page = NativePage::new(
                                &self.plane,
                                controller.clone(),
                                key,
                                Rc::downgrade(&self.tab_exits),
                                self.window.clone(),
                            );
                            if page.is_err() {
                                close_unused_controller(Ok(Some(controller)));
                            }
                            page
                        });
                    match native {
                        Ok(native) => {
                            if let Some(navigation) = page.navigation.take()
                                && let Err(error) = native.navigate(&navigation)
                            {
                                page.failure = Some(error.to_string());
                            } else {
                                page.native = Some(native);
                            }
                        }
                        Err(error) => page.failure = Some(error.to_string()),
                    }
                }
            }
        }
        for key in self.order.clone() {
            self.start_page(key);
        }
    }

    fn place(
        &mut self,
        placements: &[EmbeddedViewPlacement],
        scale: f64,
    ) -> windows::core::Result<()> {
        // SAFETY: This is only called from the owning window's frame commit.
        unsafe { self.plane.root.RemoveAllVisuals()? };
        let mut previous = None;
        for placement in placements {
            if let Some(page) = self
                .pages
                .get_mut(&placement.key)
                .and_then(|page| page.native.as_mut())
            {
                page.place(placement, scale)?;
                // SAFETY: The new visual is above the previous underlay and below the UI branch.
                unsafe {
                    self.plane
                        .root
                        .AddVisual(&page.clip_visual, true, previous.as_ref())?
                };
                previous = Some(page.clip_visual.clone());
            }
        }
        self.cancel_touches(|key| !placements.iter().any(|placement| placement.key == key));
        for (key, page) in &mut self.pages {
            if !placements.iter().any(|placement| placement.key == *key)
                && let Some(native) = &mut page.native
            {
                native.hide()?;
            }
        }
        // SAFETY: Submit the updated composition tree on the window thread.
        unsafe { self.plane.device.Commit()? };
        self.update_mouse_placements(placements, scale);
        self.pages.retain(|key, _| {
            self.order.contains(key) || placements.iter().any(|placement| placement.key == *key)
        });
        Ok(())
    }
}

fn enqueue(queue: &Weak<RefCell<Vec<Message>>>, window: &WindowWeak<dyn Window>, message: Message) {
    if let Some(queue) = queue.upgrade() {
        queue.borrow_mut().push(message);
        if let Some(window) = window.upgrade() {
            window.request_redraw();
        }
    } else if let Message::Controller(_, result) = message {
        close_unused_controller(result);
    }
}

fn close_unused_controller(
    result: windows::core::Result<Option<ICoreWebView2CompositionController>>,
) {
    if let Ok(Some(composition)) = result
        && let Ok(controller) = composition.cast::<ICoreWebView2Controller>()
    {
        // SAFETY: The completion callback is in the controller's apartment.
        let _ = unsafe { controller.Close() };
    }
}

struct Host(Rc<RefCell<State>>);

impl EmbeddedViewHost for Host {
    fn mounted_views(&self) -> Vec<EmbeddedViewKey> {
        let mut host = self.0.borrow_mut();
        host.poll();
        host.order
            .iter()
            .copied()
            .filter(|key| {
                host.pages
                    .get(key)
                    .is_some_and(|page| page.native.is_some())
            })
            .collect()
    }

    fn place_views(&mut self, placements: &[EmbeddedViewPlacement], scale: f64) {
        if let Err(error) = self.0.borrow_mut().place(placements, scale) {
            tracing::warn!(%error, "WebView2 placement failed");
        }
    }

    fn window_event(&mut self, event: &WindowEvent, modifiers: Modifiers, ui_buttons: u32) -> bool {
        let mut state = self.0.borrow_mut();
        state.touch_event(event, modifiers) || state.mouse_event(event, modifiers, ui_buttons)
    }

    fn supports_keyboard_navigation(&self) -> bool {
        true
    }

    fn enter_view(&mut self, focus: EmbeddedViewFocus) {
        let reason = if focus.backwards {
            COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS
        } else {
            COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT
        };
        self.0.borrow_mut().focus_page(focus.key, reason);
    }

    fn take_tab_exits(&mut self) -> Vec<EmbeddedViewFocus> {
        let mut state = self.0.borrow_mut();
        let exits = std::mem::take(&mut *state.tab_exits.borrow_mut());
        if !exits.is_empty() {
            state.relinquish_focus();
        }
        exits
    }

    fn cursor(&self) -> Option<CursorIcon> {
        self.0.borrow().hover_cursor()
    }
}

/// WebView2 resources owned by one Windows window.
pub struct WebViews(Weak<RefCell<State>>);

impl WebViews {
    /// Attach to a window opened with a transparent background. The directory
    /// is passed to WebView2 for its profile and cache.
    pub fn attach(
        context: &mut ExtensionContext<'_>,
        key: WindowResourceKey,
        data_directory: &Path,
    ) -> Result<Self, WebViewError> {
        let app = find_window_by_key(context.windows.values_mut(), key)
            .ok_or(WebViewError::WindowUnavailable)?;
        let shell = app.state.as_ref().ok_or(WebViewError::WindowUnavailable)?;
        let window = shell.window();
        let RawWindowHandle::Win32(handle) = window
            .window_handle()
            .map_err(|_| WebViewError::WindowUnavailable)?
            .as_raw()
        else {
            return Err(WebViewError::WindowUnavailable);
        };
        let state = Rc::new(RefCell::new(State {
            hwnd: HWND(handle.hwnd.get() as *mut _),
            window: Arc::downgrade(window),
            plane: shell
                .renderer
                .windows_underlay()
                .ok_or(WebViewError::WindowUnavailable)?,
            messages: Rc::default(),
            environment: None,
            environment_error: None,
            pages: HashMap::new(),
            order: Vec::new(),
            mouse: Mouse::new(),
            tab_exits: Rc::default(),
            _apartment: Apartment::new()?,
        }));
        state.borrow().set_environment(data_directory)?;
        if !context.attach_embedded_view_host(key, Box::new(Host(state.clone()))) {
            return Err(WebViewError::WindowUnavailable);
        }
        Ok(Self(Rc::downgrade(&state)))
    }

    /// Create a persistent page. It becomes mountable after WebView2 initialization.
    pub fn create(&self) -> Result<WebView, WebViewError> {
        static NEXT_KEY: AtomicU32 = AtomicU32::new(1);
        let state = self.0.upgrade().ok_or(WebViewError::Closed)?;
        let mut host = state.borrow_mut();
        if let Some(message) = &host.environment_error {
            return Err(WebViewError::Initialization {
                message: message.clone(),
            });
        }
        let id = NEXT_KEY
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| WebViewError::KeyExhausted)?;
        let key = EmbeddedViewKey::from_parts(id, 1).ok_or(WebViewError::KeyExhausted)?;
        host.pages.insert(key, Page::default());
        host.order.push(key);
        host.start_page(key);
        host.request_redraw();
        Ok(WebView {
            state: self.0.clone(),
            key,
        })
    }
}

/// A persistent WebView2 page.
pub struct WebView {
    state: Weak<RefCell<State>>,
    key: EmbeddedViewKey,
}

impl WebView {
    /// Stable identity of the layout slot.
    pub fn key(&self) -> EmbeddedViewKey {
        self.key
    }

    /// Whether initialization has finished. Reports asynchronous failures.
    pub fn is_ready(&self) -> Result<bool, WebViewError> {
        let state = self.state.upgrade().ok_or(WebViewError::Closed)?;
        let mut state = state.borrow_mut();
        state.poll();
        let page = state.pages.get(&self.key).ok_or(WebViewError::Closed)?;
        if let Some(message) = &page.failure {
            return Err(WebViewError::Initialization {
                message: message.clone(),
            });
        }
        Ok(page.native.is_some())
    }

    /// Navigate to a URL after the controller is ready.
    pub fn load_url(&self, url: &url::Url) -> Result<(), WebViewError> {
        self.navigate(Navigation::Url(HSTRING::from(url.as_str())))
    }

    /// Load an HTML string after the controller is ready.
    pub fn load_html(&self, html: &str) -> Result<(), WebViewError> {
        self.navigate(Navigation::Html(HSTRING::from(html)))
    }

    fn navigate(&self, navigation: Navigation) -> Result<(), WebViewError> {
        let state = self.state.upgrade().ok_or(WebViewError::Closed)?;
        let mut state = state.borrow_mut();
        let page = state.pages.get_mut(&self.key).ok_or(WebViewError::Closed)?;
        if let Some(message) = &page.failure {
            return Err(WebViewError::Initialization {
                message: message.clone(),
            });
        }
        if let Some(native) = &page.native {
            native.navigate(&navigation)?;
        } else {
            page.navigation = Some(navigation);
        }
        Ok(())
    }

    /// Hide and release the page after its last accepted frame.
    pub fn close(self) {
        if let Some(state) = self.state.upgrade() {
            let mut state = state.borrow_mut();
            state.order.retain(|key| *key != self.key);
            if state
                .pages
                .get(&self.key)
                .and_then(|page| page.native.as_ref())
                .is_none_or(|native| !native.shown)
            {
                state.pages.remove(&self.key);
            }
            state.request_redraw();
        }
    }
}
