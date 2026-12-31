//! Shared native window contract. Protocol ownership stays with each driver.
#![cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
#[cfg(target_os = "linux")]
mod dialog_parent;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod drag;
pub mod keycode;
pub mod nested;
mod scheduler;
mod standalone;
#[cfg(target_os = "linux")]
pub use dialog_parent::DialogParent;
pub use scheduler::{FrameDemand, FrameGate, WindowScheduler};
pub use standalone::{run_single, run_single_with};

/// Seat identity follows input across extension filtering and popup forwarding.
/// A driver with just one input source can use the default seat (zero).
#[derive(Default)]
pub struct WindowEvents(pub Vec<WindowEvent>);
pub struct WindowEvent {
    pub seat: u32,
    pub event: UiEvent,
    pub stamp: InputStamp,
}
#[derive(Clone, Copy, Default)]
pub enum InputStamp {
    #[default]
    None,
    /// Native press serial captured when the pointer event was received.
    PointerPress(u32),
    /// Local text-input session in which the compositor queued this edit.
    Ime(u32),
    /// Native edit tied to the editor owning the input context.
    ImeClient(u64),
    /// A disabled input session can only clear the editor it belonged to.
    ImeDisabled(u64),
}
impl InputStamp {
    pub fn press_serial(self) -> Option<u32> {
        match self {
            Self::PointerPress(serial) => Some(serial),
            _ => None,
        }
    }
}
impl WindowEvent {
    /// Dispatch a queued, single-seat event. Validate the IME recipient after
    /// preparing input: a pending rebuild may have replaced the editor.
    /// Multi-seat protocols validate their session and seat in the driver.
    pub fn dispatch(
        self,
        host: &mut dyn Host,
        text: &mut TextContext,
    ) -> Result<Option<EventResponse>, Whatever> {
        host.source()
            .prepare_for_input(text, &self.event)
            .whatever_context("Prepare native input")?;
        Ok(Some(match (self.stamp, self.event) {
            (InputStamp::ImeClient(id), UiEvent::Ime(edit)) => {
                if host.native_ime_state().is_none_or(|s| s.client_id != id) {
                    return Ok(None);
                }
                host.dispatch_ime(edit, id)
            }
            (_, event) => host.dispatch(event),
        }))
    }
}
impl WindowEvents {
    pub fn push(&mut self, event: UiEvent) {
        self.0.push(WindowEvent {
            seat: 0,
            event,
            stamp: InputStamp::None,
        });
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
pub use plico_renderer::platform::WindowResourceKey as Key;
use plico_renderer::{
    EventResponse, FrameSource, Scene, TextContext, UiEvent, WakeCallback, WindowCommand,
    WindowMetrics, WindowOptions,
};
use plico_wgpu::{SurfaceHost, WgpuWindow};
use snafu::{ResultExt, Whatever};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Straight-alpha RGBA8 drag image with a surface-relative origin.
pub struct DragPixels {
    pub size: [u32; 2],
    pub offset: [i32; 2],
    pub bytes: Vec<u8>,
}

/// Optional desktop services around the renderer's platform-independent source.
pub trait Host {
    fn refresh_millihertz(&self) -> Option<u32> {
        None
    }
    fn source(&mut self) -> &mut dyn FrameSource;
    /// Follow the desktop's middle-button paste preference when available.
    fn primary_paste_enabled(&self) -> bool {
        true
    }
    fn dispatch(&mut self, event: UiEvent) -> EventResponse {
        self.source().handle_event(event)
    }
    /// Deliver an IME edit to the client validated by the native input session.
    /// Asynchronous child views must revalidate the same ID on delivery.
    fn dispatch_ime(&mut self, event: plico_renderer::ImeEvent, client: u64) -> EventResponse {
        if matches!(event, plico_renderer::ImeEvent::Disabled)
            && !self
                .native_ime_state()
                .is_some_and(|state| state.client_id == client)
        {
            return EventResponse::IGNORED;
        }
        self.dispatch(UiEvent::Ime(event))
    }
    /// Dispatch input with a move callback valid for this event's native seat.
    fn dispatch_with_window_move(
        &mut self,
        event: UiEvent,
        _start: &mut dyn FnMut(plico_renderer::PointerProperties) -> bool,
    ) -> EventResponse {
        self.dispatch(event)
    }
    /// Let a native child claim the combined pinch before the host receives its components.
    fn trackpad_pinch(
        &mut self,
        _seat: u32,
        _position: Option<plico_renderer::Point>,
        _delta: f64,
        _phase: plico_renderer::GesturePhase,
    ) -> bool {
        false
    }
    fn native_pointer_cursor(&mut self) -> plico_renderer::style::CursorStyle {
        FrameSource::pointer_cursor(self.source())
    }
    fn native_ime_state(&mut self) -> Option<plico_renderer::ImeState> {
        FrameSource::ime_state(self.source())
    }
    fn set_wake(&mut self, wake: WakeCallback) {
        self.source().set_wake_callback(wake);
    }
    fn poll(&mut self, _commands: &mut Vec<WindowCommand>) -> bool {
        self.source().poll_async()
    }
    fn update_metrics(&mut self, _metrics: &mut WindowMetrics) {}
    fn drag_pixels(
        &mut self,
        _gpu: &mut WgpuWindow,
        _req: &plico_renderer::NativeDragRequest,
    ) -> Option<DragPixels> {
        None
    }
    /// Install optional fallback before input or surface setup. Must be idempotent.
    fn configure_text_fallback(&self, text: &mut TextContext) {
        text.enable_portable_fallback();
    }
    fn before_frame(&mut self, _text: &mut TextContext, _gpu: &mut WgpuWindow) {}
    fn frame_presented(&mut self, _gpu: &mut WgpuWindow, _sample: FrameSample) {}
    fn finish_scene(
        &mut self,
        _scene: &mut Scene,
        _metrics: WindowMetrics,
        _text: &mut TextContext,
        _gpu: &mut WgpuWindow,
    ) -> peniko::Color {
        self.source().base_color()
    }
    fn exiting(&self) -> bool {
        false
    }
}

impl Host for &mut dyn FrameSource {
    fn source(&mut self) -> &mut dyn FrameSource {
        *self
    }
}

/// Timings for one application frame, including a skipped or deferred present.
pub struct FrameSample {
    pub nodes: usize,
    pub build_ms: f64,
    pub scene_ms: f64,
    pub present_ms: f64,
    pub accepted: bool,
}

/// MIME representations for one selection. Completion runs on the event thread.
pub type SelectionData = std::collections::BTreeMap<String, Vec<u8>>;
pub type SelectionRead = Box<dyn FnOnce(SelectionData)>;

/// A display-owned clipboard for drivers that require the active seat's serial.
pub trait Clipboard {
    fn formats(&self) -> Vec<String>;
    fn read(&self, formats: Vec<String>, complete: SelectionRead);
    fn write(&self, data: SelectionData) -> Result<(), String>;
    fn clear_owned(&self) -> Result<(), String>;
}

/// One dispatch queue per desktop connection. Keys are allocated by the shell.
/// Relative popups are portable. Desktop coordinates are optional.
pub trait Driver {
    /// Process-level events survive launch before the first native window exists.
    fn application_events(&mut self) -> Vec<UiEvent> {
        Vec::new()
    }
    fn clipboard(&self, _key: Key) -> Option<std::rc::Rc<dyn Clipboard>> {
        None
    }
    /// Consume the desktop-provided activation token for this window, when supported.
    fn activate_with_token(&mut self, _key: Key, _token: &str) -> bool {
        false
    }
    fn wake(&self) -> WakeCallback;
    fn frame(&self, key: Key) -> Option<&WindowFrame>;
    fn window_wake(&self, key: Key) -> WakeCallback {
        let wake = self.wake();
        match self.frame(key) {
            Some(frame) => frame.signal(wake),
            None => wake,
        }
    }
    fn needs_tick(&self, key: Key, source: &dyn FrameSource) -> bool {
        self.frame(key).is_some_and(WindowFrame::woken)
            || self.timeout(key, source) == Some(Duration::ZERO)
    }
    fn open(&mut self, key: Key, options: WindowOptions) -> Result<(), Whatever>;
    fn open_modal(
        &mut self,
        _key: Key,
        _owner: Key,
        _options: WindowOptions,
    ) -> Result<(), Whatever> {
        snafu::whatever!("Modal toplevels are unavailable on this backend")
    }
    /// Whether popup surfaces can rely on desktop alpha compositing.
    fn transparent_popups(&self) -> bool {
        true
    }
    /// Return the seat ID used to request a native popup grab, if any.
    fn popup(
        &mut self,
        key: Key,
        owner: Key,
        options: WindowOptions,
        anchor: [i32; 2],
        rtl: bool,
    ) -> Result<Option<u32>, Whatever>;
    /// Remove a surface and return terminal input events for a retained view.
    fn remove(&mut self, key: Key) -> WindowEvents;
    fn dispatch(&mut self, timeout: Option<Duration>) -> Result<(), Whatever>;
    fn dispatch_with_hosts(
        &mut self,
        timeout: Option<Duration>,
        _hosts: &mut dyn nested::Hosts,
    ) -> Result<(), Whatever> {
        self.dispatch(timeout)
    }
    fn request_redraw(&mut self, key: Key);
    fn command(&mut self, key: Key, cmd: WindowCommand);
    /// Lend hosts while a native command synchronously changes window geometry.
    fn command_with_hosts(
        &mut self,
        key: Key,
        cmd: WindowCommand,
        _hosts: &mut dyn nested::Hosts,
    ) -> Result<(), Whatever> {
        self.command(key, cmd);
        Ok(())
    }
    fn timeout(&self, key: Key, source: &dyn FrameSource) -> Option<Duration>;
    fn tick(&mut self, key: Key, host: &mut dyn Host) -> Result<bool, Whatever>;
    #[cfg(target_os = "linux")]
    fn dialog_parent(&self, _key: Key) -> Option<DialogParent> {
        None
    }
    fn supports_display_idle_inhibition(&self) -> bool {
        false
    }
    /// Keep the native surface alive while a child dialog borrows its handles.
    fn surface_host(&self, key: Key) -> Option<Arc<dyn SurfaceHost>>;
    fn raw_handle(&self, key: Key) -> Option<raw_window_handle::RawWindowHandle> {
        Some(self.surface_host(key)?.window_handle().ok()?.as_raw())
    }
    fn keyboard_focused(&self, _key: Key, _seat: Option<u32>) -> bool {
        false
    }
    fn resize(&mut self, key: Key, width: u32, height: u32) -> bool;
    /// Logical client extent to restore after leaving compositor-managed sizing.
    fn windowed_size(&self, _key: Key) -> Option<(u32, u32)> {
        None
    }
    /// Presentation mode to restore when recreating this surface.
    fn window_mode(&self, _key: Key) -> Option<WindowMode> {
        None
    }
    fn position(&mut self, _key: Key, _at: [i32; 2]) -> bool {
        false
    }
    fn place_top_right(&mut self, _key: Key, _margin: u32) -> bool {
        false
    }
    fn capture(&mut self, key: Key) -> Result<([u32; 2], Vec<u8>), String>;
    fn events(&mut self, key: Key) -> Option<&mut WindowEvents>;
    #[cfg(target_os = "windows")]
    fn windows_underlay(
        &mut self,
        key: Key,
        host: &mut dyn Host,
    ) -> Option<plico_wgpu::WindowsUnderlay>;
    fn supports_transparency(&self, key: Key) -> bool {
        self.frame(key)
            .is_some_and(WindowFrame::supports_transparency)
    }
    fn monitor_size(&self, key: Key) -> Option<[u32; 2]>;
    /// Nominal refresh rate of the current output, when known.
    fn monitor_refresh_millihertz(&self, _key: Key) -> Option<u32> {
        None
    }
    fn text(&mut self, key: Key) -> Option<&mut TextContext>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowMode {
    pub maximized: bool,
    pub fullscreen: bool,
}

#[derive(plico::Defaults)]
pub struct WindowFrame {
    gpu: Option<WgpuWindow>,
    #[initial(TextContext::for_native_window())]
    pub text: TextContext,
    #[initial(Scene::new())]
    scene: Scene,
    #[initial(peniko::Color::TRANSPARENT)]
    base: peniko::Color,
    scheduler: WindowScheduler,
    notified: Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Default)]
enum FrameRetry {
    #[default]
    Ready,
    SurfaceWake,
    At(Instant),
}

impl FrameRetry {
    fn after_present(
        accepted: bool,
        surface_pending: bool,
        now: Instant,
        interval: Duration,
    ) -> Self {
        if accepted {
            Self::Ready
        } else if surface_pending {
            Self::SurfaceWake
        } else {
            Self::At(now + interval)
        }
    }

    fn delay(&self, now: Instant) -> Option<Duration> {
        match self {
            Self::Ready => Some(Duration::ZERO),
            Self::SurfaceWake => None,
            Self::At(at) => Some(at.saturating_duration_since(now)),
        }
    }
}
#[cfg(test)]
#[test]
fn deferred_frame_waits_for_surface_wake_or_bounded_retry() {
    let now = Instant::now();
    let later = now + Duration::from_secs(1);
    assert_eq!(
        FrameRetry::after_present(false, true, now, Duration::from_millis(16)).delay(later),
        None
    );
    let retry = FrameRetry::after_present(false, false, now, Duration::from_millis(16));
    assert_eq!(retry.delay(now), Some(Duration::from_millis(16)));
    assert_eq!(retry.delay(later), Some(Duration::ZERO));
    assert_eq!(
        FrameRetry::after_present(true, false, now, Duration::from_millis(16)).delay(now),
        Some(Duration::ZERO),
    );
}

pub enum Present {
    Submitted,
    Unchanged,
    Deferred,
}
impl WindowFrame {
    pub fn drag_pixels(
        &mut self,
        host: &mut dyn Host,
        req: &plico_renderer::NativeDragRequest,
    ) -> Option<DragPixels> {
        host.drag_pixels(self.gpu.as_mut()?, req)
    }
    pub fn supports_transparency(&self) -> bool {
        self.gpu
            .as_ref()
            .is_some_and(WgpuWindow::supports_transparency)
    }
    pub fn capture(&mut self, m: WindowMetrics) -> Result<([u32; 2], Vec<u8>), String> {
        let gpu = self.gpu.as_mut().ok_or("Surface not ready")?;
        let size = [m.physical_width, m.physical_height];
        gpu.capture_rgba(&self.scene, size, self.base)
            .map(|pixels| (size, pixels))
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    pub fn presentation_deferred(&self) -> bool {
        self.gpu
            .as_ref()
            .is_some_and(WgpuWindow::presentation_deferred)
    }
    pub fn maintenance(&self) -> Option<Duration> {
        let gpu = self.gpu.as_ref()?;
        gpu.maintenance_deadline()
            .into_iter()
            .chain(gpu.presentation_deadline())
            .min()
            .map(|t| t.saturating_duration_since(Instant::now()))
    }
    /// Target the window that owns an async operation without forcing a
    /// redraw of other surfaces. This flag is independent of GPU readiness.
    pub fn signal(&self, wake: WakeCallback) -> WakeCallback {
        let pending = self.notified.clone();
        Arc::new(move || {
            pending.store(true, std::sync::atomic::Ordering::Release);
            wake();
        })
    }
    pub fn woken(&self) -> bool {
        self.notified.load(std::sync::atomic::Ordering::Acquire)
    }
    pub fn maintain(&mut self, host: &mut dyn Host) -> Result<bool, Whatever> {
        self.notified
            .swap(false, std::sync::atomic::Ordering::AcqRel);
        let Some(gpu) = &mut self.gpu else {
            // Pending input may need layout before a surface is available.
            host.configure_text_fallback(&mut self.text);
            return Ok(false);
        };
        gpu.maintain(Instant::now());
        let mut dirty = gpu.take_surface_ready();
        if gpu.device_lost() {
            host.source().set_gpu_context(None);
            if gpu
                .recover_device()
                .whatever_context("Recover GPU device")?
            {
                gpu.configure_text(&mut self.text)
                    .whatever_context("Restore text resources")?;
                host.source().set_gpu_context(gpu.gpu_context());
                dirty = true;
            }
        }
        if dirty {
            self.scheduler.retry = FrameRetry::Ready;
        }
        Ok(dirty)
    }
    fn build(
        &mut self,
        host: &mut dyn Host,
        m: WindowMetrics,
    ) -> Result<(usize, f64, f64), Whatever> {
        let Some(gpu) = self.gpu.as_mut() else {
            snafu::whatever!("Cannot build a frame before initializing the renderer");
        };
        self.scene.reset();
        host.before_frame(&mut self.text, gpu);
        let (nodes, build_ms, scene_ms) = host
            .source()
            .render_frame(
                &mut self.scene,
                &mut self.text,
                (m.logical_width, m.logical_height),
                m.scale_factor,
            )
            .whatever_context("Build native frame")?;
        self.base = host.finish_scene(&mut self.scene, m, &mut self.text, gpu);
        if !self.text.has_portable_fallback()
            && let Some(error) = self.text.take_native_paragraph_error()
        {
            snafu::whatever!("Native paragraph layout failed: {error}");
        }
        Ok((nodes, build_ms, scene_ms))
    }

    /// Process explicit host work, including captures and semantics, without
    /// acquiring a drawable. Only valid after the window's first presentation.
    pub fn settle_occluded(
        &mut self,
        host: &mut dyn Host,
        m: WindowMetrics,
    ) -> Result<(), Whatever> {
        self.scheduler.retry = FrameRetry::Ready;
        self.build(host, m)?;
        Ok(())
    }

    pub fn set_occluded(&mut self, hidden: bool) {
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_occluded(hidden, Instant::now());
            if !hidden {
                gpu.invalidate_presentation();
            }
        }
    }

    pub fn prepare_surface(
        &mut self,
        host: &mut dyn Host,
        surface: Arc<dyn SurfaceHost>,
        transparent: bool,
        wake: &WakeCallback,
    ) -> Result<&mut WgpuWindow, Whatever> {
        if self.gpu.is_none() {
            let mut gpu = WgpuWindow::from_host_with_clock(
                surface,
                transparent || host.source().base_color().components[3] < 1.,
                true,
            )
            .whatever_context("Create native GPU surface")?;
            host.configure_text_fallback(&mut self.text);
            gpu.configure_text(&mut self.text)
                .whatever_context("Configure text")?;
            gpu.set_surface_wake(self.signal(wake.clone()));
            host.source().set_gpu_context(gpu.gpu_context());
            self.gpu = Some(gpu);
        }
        Ok(self.gpu.as_mut().unwrap())
    }
    pub fn draw(
        &mut self,
        host: &mut dyn Host,
        surface: Arc<dyn SurfaceHost>,
        transparent: bool,
        m: WindowMetrics,
        wake: &WakeCallback,
    ) -> Result<Present, Whatever> {
        self.prepare_surface(host, surface, transparent, wake)?;
        let (nodes, build_ms, scene_ms) = self.build(host, m)?;
        let gpu = self.gpu.as_mut().unwrap();
        let start = Instant::now();
        // Win32 and AppKit create a hidden window and reveals it only after the first
        // retained frame is ready. Linux drivers map their own surfaces.
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        let result = gpu.present_initial(&self.scene, self.base);
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let result = gpu.present(&self.scene, self.base);
        let accepted = result.whatever_context("Present native frame")?;
        host.frame_presented(
            gpu,
            FrameSample {
                nodes,
                build_ms,
                scene_ms,
                present_ms: start.elapsed().as_secs_f64() * 1000.,
                accepted,
            },
        );
        self.scheduler.presented(
            Instant::now(),
            accepted,
            gpu.surface_acquire_pending(),
            gpu.last_present_skipped(),
            host.refresh_millihertz(),
        );
        #[cfg(target_os = "macos")]
        if gpu.presentation_deferred() {
            // The transaction has its own deadline or display-link wake.
            self.scheduler.retry = FrameRetry::Ready;
        }
        Ok(if !accepted {
            Present::Deferred
        } else if gpu.last_present_skipped() {
            Present::Unchanged
        } else {
            Present::Submitted
        })
    }
}

#[test]
fn async_wake_marks_only_the_owning_frame() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let a = WindowFrame::default();
    let b = WindowFrame::default();
    let count = Arc::new(AtomicUsize::new(0));
    let sent = count.clone();
    let signal = a.signal(Arc::new(move || {
        sent.fetch_add(1, Ordering::Relaxed);
    }));
    signal();
    assert!(a.woken());
    assert!(!b.woken());
    // A parked or removed frame may never enter maintain(). Do not suppress
    // later notifications for background work on its source.
    drop(a);
    signal();
    assert_eq!(count.load(Ordering::Relaxed), 2);
}
