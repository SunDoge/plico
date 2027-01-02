//! Win32 lifetime and geometry. See MyGO internal/windows/{app,window}.go
//! at 492277acc for DPI change handling and native message flow.
use super::surface::Surface;
use super::*;
use plico_renderer::platform::{WindowInputMode, WindowLevel};
use std::{
    cell::{Cell, RefCell},
    num::NonZeroIsize,
};
use windows_sys::{
    Win32::{System::LibraryLoader::GetModuleHandleW, UI::Input::KeyboardAndMouse::*},
    w,
};

const CLASS: *const u16 = w!("Plico.Win32.Window");
pub(super) const TRACK_TIMER: usize = 0x504c;
pub(super) const DESTROY: u32 = WM_APP + 1;
thread_local! {
    static INBOXES: RefCell<HashMap<HWND, Rc<Inbox>>> = RefCell::default();
}

#[derive(Default)]
pub(super) struct Inbox {
    pub events: RefCell<WindowEvents>,
    pub last_drop: Cell<i64>,
    pub close: Cell<bool>,
    preferences: Cell<bool>,
    tracking: Cell<u32>,
    maximized: Cell<bool>,
    pub changed: Cell<bool>,
    pub input: input::Input,
    min: Cell<Option<(u32, u32)>>,
    max: Cell<Option<(u32, u32)>>,
    passthrough: Cell<bool>,
    edges: Cell<plico_renderer::platform::WindowResizeEdges>,
}
impl Inbox {
    pub fn pending(&self) -> bool {
        self.close.get() || self.changed.get() || !self.events.borrow().is_empty()
    }
    pub fn push(&self, event: UiEvent) {
        self.events.borrow_mut().push(event);
    }
}

pub(super) fn register() -> Result<(), Whatever> {
    // SAFETY: the class name and procedure are static. An existing host may
    // already have selected a process DPI policy, in which case it wins.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: CLASS,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            snafu::whatever!(
                "Register Win32 window class: {}",
                std::io::Error::last_os_error()
            );
        }
    }
    Ok(())
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let inbox = INBOXES.with(|all| all.borrow().get(&hwnd).cloned());
    // SAFETY: Windows invokes this on the creating thread. Copy the inbox
    // reference before calling back into Win32, which may re-enter this proc.
    unsafe {
        // Initial maximization can precede inbox registration.
        if msg == WM_WINDOWPOSCHANGING && lp != 0 && IsZoomed(hwnd) != 0 {
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            if style & (WS_POPUP | WS_MAXIMIZEBOX) == WS_POPUP | WS_MAXIMIZEBOX {
                fit_maximized(&mut *(lp as *mut WINDOWPOS));
            }
        }
        if let Some(i) = inbox {
            match msg {
                WM_DROPFILES => {
                    drag::receive(hwnd, &i, wp as _);
                    return 0;
                }
                WM_CLOSE => {
                    i.close.set(true);
                    return 0;
                }
                WM_ERASEBKGND => return 1,
                WM_PAINT => {
                    ValidateRect(hwnd, null());
                    i.changed.set(true);
                    return 0;
                }
                WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
                    i.preferences.set(true);
                    i.changed.set(true);
                }
                WM_ENTERSIZEMOVE | WM_ENTERMENULOOP => {
                    i.tracking.set(i.tracking.get() + 1);
                    SetTimer(hwnd, TRACK_TIMER, USER_TIMER_MINIMUM, None);
                }
                WM_EXITSIZEMOVE | WM_EXITMENULOOP => {
                    i.tracking.set(i.tracking.get().saturating_sub(1));
                    if i.tracking.get() == 0 {
                        KillTimer(hwnd, TRACK_TIMER);
                    }
                    i.changed.set(true);
                }
                WM_TIMER if wp == TRACK_TIMER && i.tracking.get() > 0 => {
                    plico_window::nested::tick(hwnd as usize);
                    return 0;
                }
                WM_SIZE | WM_MOVE | WM_DISPLAYCHANGE | WM_SHOWWINDOW => {
                    i.changed.set(true);
                    if msg == WM_SIZE && wp != SIZE_MINIMIZED as usize {
                        // Maximize/restore don't enter the interactive sizing loop.
                        // Fit and present before DWM exposes the new client area.
                        let maximized = wp == SIZE_MAXIMIZED as usize;
                        if i.maximized.replace(maximized) != maximized || i.tracking.get() > 0 {
                            plico_window::nested::tick(hwnd as usize);
                        }
                    }
                }
                WM_SETFOCUS | WM_KILLFOCUS => {
                    i.changed.set(true);
                    i.push(UiEvent::Focus(msg == WM_SETFOCUS));
                }
                WM_DPICHANGED if lp != 0 => {
                    let r = *(lp as *const RECT);
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                    i.changed.set(true);
                    return 0;
                }
                WM_GETMINMAXINFO if lp != 0 => {
                    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                    let dpi = GetDpiForWindow(hwnd);
                    let limits = &mut *(lp as *mut MINMAXINFO);
                    if let Some(size) = i.min.get() {
                        limits.ptMinTrackSize = outer(size, style, dpi);
                    }
                    if let Some(size) = i.max.get() {
                        limits.ptMaxTrackSize = outer(size, style, dpi);
                    }
                    return 0;
                }
                WM_NCHITTEST if i.passthrough.get() => return HTTRANSPARENT as LRESULT,
                WM_NCHITTEST if !i.edges.get().is_empty() && IsZoomed(hwnd) == 0 => {
                    let mut p = input::point(lp);
                    ScreenToClient(hwnd, &mut p);
                    let mut rect = RECT::default();
                    GetClientRect(hwnd, &mut rect);
                    return hit(
                        i.edges.get(),
                        p,
                        rect,
                        (GetDpiForWindow(hwnd) / 16).max(1) as i32,
                    );
                }
                _ => {}
            }
            if let Some(r) = input::message(hwnd, &i, msg, wp, lp) {
                return r;
            }
        } else if msg == DESTROY {
            DestroyWindow(hwnd);
            return 0;
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}
fn hit(e: plico_renderer::platform::WindowResizeEdges, p: POINT, r: RECT, b: i32) -> LRESULT {
    use plico_renderer::platform::WindowResizeEdges as Edge;
    let left = p.x < b && e.contains(Edge::LEFT);
    let right = p.x >= r.right - b && e.contains(Edge::RIGHT);
    let top = p.y < b && e.contains(Edge::TOP);
    let bottom = p.y >= r.bottom - b && e.contains(Edge::BOTTOM);
    (match (left, right, top, bottom) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, _, _, _) => HTLEFT,
        (_, true, _, _) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ => HTCLIENT,
    }) as LRESULT
}

fn outer((width, height): (u32, u32), style: u32, dpi: u32) -> POINT {
    let px = |n: u32| {
        (n as f64 * dpi as f64 / 96.)
            .round()
            .clamp(1., i32::MAX as f64 / 2.) as i32
    };
    let mut r = RECT {
        right: px(width),
        bottom: px(height),
        ..Default::default()
    };
    // SAFETY: stack-owned output rectangle, no menu.
    unsafe {
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
    }
    POINT {
        x: r.right - r.left,
        y: r.bottom - r.top,
    }
}
// Like MyGO's maximizeInWorkArea, use the proposed screen coordinates:
// WM_GETMINMAXINFO describes the primary monitor even for secondary displays.
fn fit_maximized(pos: &mut WINDOWPOS) {
    if pos.flags & (SWP_NOMOVE | SWP_NOSIZE) != 0 {
        return;
    }
    let rect = RECT {
        left: pos.x,
        top: pos.y,
        right: pos.x + pos.cx,
        bottom: pos.y + pos.cy,
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: both rectangles are stack-owned and the monitor is queried synchronously.
    unsafe {
        let monitor = MonitorFromRect(&rect, MONITOR_DEFAULTTONULL);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
    }
    let screen = info.rcMonitor;
    if rect.left <= screen.left
        && rect.top <= screen.top
        && rect.right >= screen.right
        && rect.bottom >= screen.bottom
    {
        let work = info.rcWork;
        pos.x = work.left;
        pos.y = work.top;
        pos.cx = work.right - work.left;
        pos.cy = work.bottom - work.top;
    }
}

fn style(o: &WindowOptions, popup: bool) -> u32 {
    if popup {
        WS_POPUP
    } else if !o.decorations {
        // Preserve the native maximize capability without drawing a caption.
        // Fullscreen windows and transient popups never have WS_MAXIMIZEBOX.
        WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | if o.resizable { WS_MAXIMIZEBOX } else { 0 }
    } else if o.resizable {
        WS_OVERLAPPEDWINDOW
    } else {
        WS_OVERLAPPEDWINDOW & !(WS_THICKFRAME | WS_MAXIMIZEBOX)
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub(super) struct Window {
    backdrop: Option<crate::Backdrop>,
    pub clock: clock::Subscription,
    pub frame: WindowFrame,
    pub surface: Arc<Surface>,
    pub inbox: Rc<Inbox>,
    _icon: Option<settings::Icon>,
    pub inhibit_idle: bool,
    pub owner: HWND,
    pub options: WindowOptions,
    pub metrics: WindowMetrics,
    pub previous: Option<WindowMetrics>,
    pub windowed: (u32, u32),
    pub events: WindowEvents,
    pub dirty: bool,
    pub consume: bool,
    popup: bool,
    modal: bool,
    restore: Option<WINDOWPLACEMENT>,
}

impl Window {
    pub fn hwnd(&self) -> HWND {
        self.surface.hwnd()
    }
    pub fn create(
        k: Key,
        options: WindowOptions,
        owner: HWND,
        anchor: Option<([i32; 2], bool)>,
    ) -> Result<Self, Whatever> {
        let popup = anchor.is_some();
        let modal = !owner.is_null() && !popup;
        if modal && unsafe { IsWindowEnabled(owner) } == 0 {
            snafu::whatever!("Open nested modals on the active dialog, not its disabled owner");
        }
        let mut ex = if popup {
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
        } else {
            0
        };
        if options.background.requires_alpha() {
            ex |= WS_EX_NOREDIRECTIONBITMAP;
        }
        let s = style(&options, popup);
        let size = options.initial_inner_size;
        // SAFETY: class is registered, title lives through CreateWindowExW,
        // and owner is a live window on this same thread or null.
        unsafe {
            let dpi = if owner.is_null() {
                GetDpiForSystem()
            } else {
                GetDpiForWindow(owner)
            };
            let requested = outer(size, s, dpi);
            let mut extent = requested;
            let scale = |v: i32| (v as f64 * dpi as f64 / 96.).round() as i32;
            let (x, y) = if let Some(([x, y], rtl)) = anchor {
                let mut p = POINT {
                    x: scale(x),
                    y: scale(y),
                };
                ClientToScreen(owner, &mut p);
                let mut area = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let x = p.x.saturating_sub(if rtl { extent.x } else { 0 });
                if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut area) != 0 {
                    let r = area.rcWork;
                    let y = if p.y.saturating_add(extent.y) > r.bottom {
                        p.y.saturating_sub(extent.y)
                    } else {
                        p.y
                    };
                    (
                        x.clamp(r.left, (r.right - extent.x).max(r.left)),
                        y.clamp(r.top, (r.bottom - extent.y).max(r.top)),
                    )
                } else {
                    (x, p.y)
                }
            } else if let Some((x, y)) = options.initial_position {
                (scale(x), scale(y))
            } else if options.centered || modal {
                // As in MyGO placeInitially, center in the work area. A tall
                // client must leave both its titlebar and footer accessible.
                let monitor = if owner.is_null() {
                    MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
                } else {
                    MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST)
                };
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut info) == 0 {
                    (CW_USEDEFAULT, CW_USEDEFAULT)
                } else {
                    let work = info.rcWork;
                    let width = work.right - work.left;
                    let height = work.bottom - work.top;
                    if options.resizable && !options.fullscreen {
                        let min = outer(options.min_inner_size.unwrap_or((1, 1)), s, dpi);
                        extent.x = extent.x.min(width.max(min.x));
                        extent.y = extent.y.min(height.max(min.y));
                    }
                    (
                        work.left + (width - extent.x).max(0) / 2,
                        work.top + (height - extent.y).max(0) / 2,
                    )
                }
            } else if s & WS_POPUP != 0 {
                (0, 0)
            } else {
                (CW_USEDEFAULT, CW_USEDEFAULT)
            };
            // The host publishes metrics before the first show. Apply the
            // maximized placement even for windows shown without activation.
            let maximized = options.maximized && !options.fullscreen && !popup;
            let hwnd = CreateWindowExW(
                ex,
                CLASS,
                wide(&options.title).as_ptr(),
                if maximized { s | WS_MAXIMIZE } else { s },
                x,
                y,
                extent.x,
                extent.y,
                owner,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            let Some(id) = NonZeroIsize::new(hwnd as isize) else {
                snafu::whatever!("Create Win32 window: {}", std::io::Error::last_os_error());
            };
            let show_mode = if popup || !options.activate_on_show {
                SW_SHOWNA
            } else if options.maximized && !options.fullscreen {
                SW_SHOWMAXIMIZED
            } else {
                SW_SHOW
            };
            let surface = Arc::new(Surface {
                id,
                show_mode,
                thread: GetCurrentThreadId(),
            });
            let inbox = Rc::new(Inbox::default());
            inbox.maximized.set(IsZoomed(hwnd) != 0);
            inbox.min.set(options.min_inner_size);
            inbox.max.set(options.max_inner_size);
            inbox
                .passthrough
                .set(options.input_mode == WindowInputMode::Passthrough);
            INBOXES.with(|all| all.borrow_mut().insert(hwnd, inbox.clone()));
            if !popup && !inbox.passthrough.get() {
                windows_sys::Win32::UI::Shell::DragAcceptFiles(hwnd, 1);
            }
            if modal {
                EnableWindow(owner, 0);
            }
            let backdrop = surface.window_handle().ok().and_then(|handle| {
                crate::Backdrop::install(
                    handle,
                    options.background,
                    options.decorations,
                    surface.size()[1],
                )
            });
            let mut w = Self {
                backdrop,
                _icon: settings::Icon::install(hwnd, &options),
                inhibit_idle: false,
                clock: Default::default(),
                frame: WindowFrame::default(),
                surface,
                inbox,
                owner,
                options,
                metrics: WindowMetrics {
                    window_key: k,
                    ..Default::default()
                },
                previous: None,
                windowed: size,
                events: WindowEvents::default(),
                dirty: true,
                consume: false,
                popup,
                modal,
                restore: None,
            };
            w.inbox.preferences.set(true);
            // Recompute with the actual monitor DPI unless creation already
            // constrained the frame to the available work area.
            if !maximized && extent.x == requested.x && extent.y == requested.y {
                w.resize(size.0, size.1);
            }
            w.reframe();
            w.command(WindowCommand::SetWindowLevel(w.options.window_level));
            if w.options.fullscreen {
                w.fullscreen(true);
            }
            w.inbox.changed.set(true);
            w.collect();
            Ok(w)
        }
    }

    pub fn collect(&mut self) {
        if self.inbox.changed.replace(false) {
            let [width, height] = self.surface.size();
            let scale = self.surface.scale();
            let m = &mut self.metrics;
            m.physical_width = width;
            m.physical_height = height;
            m.logical_width = (width as f64 / scale).round().max(1.) as u32;
            m.logical_height = (height as f64 / scale).round().max(1.) as u32;
            m.scale_factor = scale;
            let h = self.surface.hwnd();
            if self.inbox.preferences.replace(false) {
                settings::refresh(h, m);
            }
            let mut r = RECT::default();
            // SAFETY: geometry queries on the live HWND.
            unsafe {
                m.maximized = IsZoomed(h) != 0;
                m.focused = GetFocus() == h;
                m.occluded = IsIconic(h) != 0;
                if GetWindowRect(h, &mut r) != 0 {
                    m.outer_x = Some(r.left);
                    m.outer_y = Some(r.top);
                }
            }
            m.fullscreen = self.restore.is_some();
            if let Some(b) = &mut self.backdrop
                && let Ok(handle) = self.surface.window_handle()
            {
                b.sync(handle, self.options.decorations && !m.fullscreen, height);
            }
            if !m.occluded && !m.maximized && !m.fullscreen {
                self.windowed = (m.logical_width, m.logical_height);
            }
            if self.previous.is_none_or(|prev| prev.occluded != m.occluded) {
                self.frame.set_occluded(m.occluded);
            }
            self.dirty = true;
        }
        self.events.0.append(&mut self.inbox.events.borrow_mut().0);
    }
    pub fn monitor(&self) -> Option<MONITORINFOEXW> {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        // SAFETY: monitor selected by Windows; valid output buffer.
        unsafe {
            (GetMonitorInfoW(
                MonitorFromWindow(self.hwnd(), MONITOR_DEFAULTTONEAREST),
                &mut info.monitorInfo,
            ) != 0)
                .then_some(info)
        }
    }
    pub fn resize(&self, width: u32, height: u32) -> bool {
        let h = self.hwnd();
        // SAFETY: the owning event thread controls size and position.
        unsafe {
            let extent = outer(
                (width, height),
                GetWindowLongW(h, GWL_STYLE) as u32,
                GetDpiForWindow(h),
            );
            SetWindowPos(
                h,
                null_mut(),
                0,
                0,
                extent.x,
                extent.y,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE,
            ) != 0
        }
    }
    pub fn position(&self, [x, y]: [i32; 2]) -> bool {
        // SAFETY: HWND is live; size and Z order remain unchanged.
        unsafe {
            SetWindowPos(
                self.hwnd(),
                null_mut(),
                x,
                y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
            ) != 0
        }
    }
    fn reframe(&self) {
        let h = self.hwnd();
        let fullscreen = self.restore.is_some();
        let edges = if !self.options.decorations && !fullscreen && !self.popup {
            self.options.effective_resize_edges()
        } else {
            plico_renderer::platform::WindowResizeEdges::empty()
        };
        self.inbox.edges.set(edges);
        // SAFETY: patch only window frame style bits, preserving visibility.
        unsafe {
            use windows_sys::Win32::Graphics::Dwm::*;
            let preference = corner_preference(
                fullscreen,
                self.options.decorations,
                self.options.corner_radius,
            );
            // Windows 10 ignores the Windows 11 contour preference.
            DwmSetWindowAttribute(
                h,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&raw const preference).cast(),
                size_of_val(&preference) as u32,
            );
            let old = GetWindowLongW(h, GWL_STYLE) as u32;
            SetWindowLongW(
                h,
                GWL_STYLE,
                ((old & !(WS_POPUP | WS_OVERLAPPEDWINDOW))
                    | style(&self.options, fullscreen || self.popup)) as i32,
            );
            SetWindowPos(
                h,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED,
            );
        }
    }
    fn fullscreen(&mut self, on: bool) {
        if self.restore.is_some() == on {
            return;
        }
        let h = self.hwnd();
        // SAFETY: save and restore placement on the same live window.
        unsafe {
            if on {
                let Some(info) = self.monitor() else { return };
                let mut saved = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                if GetWindowPlacement(h, &mut saved) == 0 {
                    return;
                }
                // A placement captured before the first present has SW_HIDE.
                // Restoring it must not hide a window that has since been shown.
                if saved.showCmd == SW_HIDE as u32 {
                    saved.showCmd = SW_SHOWNORMAL as u32;
                }
                self.restore = Some(saved);
                self.reframe();
                let r = info.monitorInfo.rcMonitor;
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            } else if let Some(saved) = self.restore.take() {
                self.reframe();
                SetWindowPlacement(h, &saved);
            }
        }
        self.inbox.changed.set(true);
    }
    pub fn command(&mut self, cmd: WindowCommand) {
        use WindowCommand::*;
        let h = self.hwnd();
        // SAFETY: commands are applied on the window thread after input dispatch.
        unsafe {
            match cmd {
                Close => self.inbox.close.set(true),
                Minimize => {
                    ShowWindow(h, SW_MINIMIZE);
                }
                Show => {
                    ShowWindow(
                        h,
                        if IsIconic(h) != 0 {
                            SW_RESTORE
                        } else {
                            SW_SHOW
                        },
                    );
                    SetForegroundWindow(h);
                }
                SetMaximized(v) => {
                    ShowWindow(h, if v { SW_MAXIMIZE } else { SW_RESTORE });
                }
                ToggleMaximized => self.command(SetMaximized(IsZoomed(h) == 0)),
                SetFullscreen(v) => self.fullscreen(v),
                ToggleFullscreen => self.fullscreen(self.restore.is_none()),
                SetTitle(title) => {
                    SetWindowTextW(h, wide(&title).as_ptr());
                }
                RestoreTitle => self.command(SetTitle(self.options.title.clone())),
                RequestAttention => {
                    FlashWindow(h, 1);
                }
                SetTitlebarOverlay(_) | SetTitlebarHeight(_) => {}
                SetDecorations(v) => {
                    self.options.decorations = v;
                    self.reframe();
                }
                SetWindowLevel(level) => {
                    let after = match level {
                        WindowLevel::AlwaysOnTop => HWND_TOPMOST,
                        WindowLevel::AlwaysOnBottom => HWND_BOTTOM,
                        WindowLevel::Normal => HWND_NOTOPMOST,
                    };
                    SetWindowPos(
                        h,
                        after,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
                    );
                }
                StartDragging => {
                    if GetKeyState(VK_LBUTTON as i32) < 0 {
                        ReleaseCapture();
                        SendMessageW(h, WM_SYSCOMMAND, (SC_MOVE | HTCAPTION) as usize, 0);
                    }
                }
            }
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        INBOXES.with(|all| all.borrow_mut().remove(&self.hwnd()));
        if self.modal {
            // SAFETY: owned children are removed before their parent.
            unsafe {
                EnableWindow(self.owner, 1);
                SetActiveWindow(self.owner);
            }
        }
    }
}

fn corner_preference(
    fullscreen: bool,
    decorated: bool,
    radius: u32,
) -> windows_sys::Win32::Graphics::Dwm::DWM_WINDOW_CORNER_PREFERENCE {
    use windows_sys::Win32::Graphics::Dwm::*;
    if fullscreen {
        DWMWCP_DONOTROUND
    } else if decorated {
        DWMWCP_DEFAULT
    } else if radius > 0 {
        DWMWCP_ROUND
    } else {
        DWMWCP_DONOTROUND
    }
}
#[test]
fn custom_frames_use_system_corners_only_when_requested() {
    use windows_sys::Win32::Graphics::Dwm::*;
    assert_eq!(corner_preference(false, true, 16), DWMWCP_DEFAULT);
    assert_eq!(corner_preference(false, false, 16), DWMWCP_ROUND);
    assert_eq!(corner_preference(false, false, 0), DWMWCP_DONOTROUND);
    assert_eq!(corner_preference(true, false, 16), DWMWCP_DONOTROUND);
}
