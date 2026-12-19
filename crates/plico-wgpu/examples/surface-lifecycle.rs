//! Main-thread native window exercise; requires `--features window`.
//! Reported latency is the CPU duration of successful present() calls, not FPS.
#[path = "surface-lifecycle/memory.rs"]
mod memory;

use kurbo::{Affine, Rect};
use peniko::{Color, Fill};
use plico_renderer::{Scene, WakeCallback};
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
use plico_wgpu::SurfaceHost;
use plico_wgpu::WgpuWindow;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use plico_window::{Driver, Key};
#[cfg(target_os = "macos")]
use plico_window_appkit::AppKitLoop as NativeLoop;
#[cfg(target_os = "windows")]
use plico_window_win32::Win32Loop as NativeLoop;
use raw_window_handle::HasWindowHandle;
use snafu::Snafu;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
#[cfg(target_os = "linux")]
#[path = "surface-lifecycle/x11.rs"]
mod x11;
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowAttributes, WindowId},
};

#[derive(Debug, Snafu)]
#[snafu(display("native surface check failed: {message}"))]
struct CheckError {
    message: String,
}
fn error(value: impl std::fmt::Display) -> CheckError {
    CheckError {
        message: value.to_string(),
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Initial,
    Warmup,
    Resize,
    ResizeAfterSync,
    Idle,
    AfterIdle,
    Hidden,
    AfterHide,
    Done,
}
impl Phase {
    fn draws(self) -> bool {
        matches!(
            self,
            Self::Initial
                | Self::Warmup
                | Self::Resize
                | Self::ResizeAfterSync
                | Self::AfterIdle
                | Self::AfterHide
        )
    }
}
struct Native {
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    window: Arc<dyn Window>,
    #[cfg(target_os = "linux")]
    window: Arc<x11::Drawable>,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    window: Arc<dyn SurfaceHost>,
    gpu: WgpuWindow,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    driver: NativeLoop,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    key: Key,
}
impl Native {
    fn request_redraw(&self) {
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        self.window.request_redraw();
    }
    fn request_resize(&mut self, width: f64, height: f64) {
        let before = self.window.surface_size();
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        let result = self.driver.resize(self.key, width as u32, height as u32);
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        let result = self
            .window
            .request_surface_size(LogicalSize::new(width, height).into());
        #[cfg(target_os = "linux")]
        let result = {
            self.window.resize([width as u32, height as u32]);
            self.window.surface_size()
        };
        eprintln!(
            "surface-resize: requested {width}x{height} logical, previous={}x{} physical, reported={result:?}",
            before.width, before.height
        );
    }
}
struct Probe {
    native: Option<Native>,
    wake: WakeCallback,
    outcome: Arc<Mutex<Option<Result<String, CheckError>>>>,
    phase: Phase,
    frame: u32,
    deadline: Option<Instant>,
    watchdog: Instant,
    warmup_start: Option<Instant>,
    warmup_elapsed: Duration,
    samples: Vec<Duration>,
    pending: u32,
    idle_ready: u32,
    idle_pass_stats: Option<[u64; 4]>,
    old_extent: [u32; 2],
}
impl Probe {
    fn fail(&mut self, failure: CheckError) {
        *self.outcome.lock().unwrap() = Some(Err(failure));
        self.phase = Phase::Done;
    }
    fn draw(&mut self) -> Result<(), CheckError> {
        if !self.phase.draws() {
            return Ok(());
        }
        let native = self
            .native
            .as_mut()
            .ok_or_else(|| error("missing native window"))?;
        let extent = native.window.surface_size();
        if extent.width == 0 || extent.height == 0 {
            return Ok(());
        }
        if matches!(self.phase, Phase::Resize | Phase::ResizeAfterSync)
            && [extent.width, extent.height] == self.old_extent
        {
            return Ok(());
        }
        let mut scene = Scene::new();
        let x = 12. + f64::from(self.frame % 48) * 2.;
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(210, 60, 40),
            None,
            &Rect::new(x, 24., x + 50., 74.),
        );
        let started = Instant::now();
        let accepted = if self.phase == Phase::Initial {
            native.gpu.present_initial(&scene, Color::BLACK)
        } else {
            native.gpu.present(&scene, Color::BLACK)
        }
        .map_err(error)?;
        let elapsed = started.elapsed();
        if !accepted {
            if native.gpu.surface_acquire_pending() {
                self.pending += 1;
            } else {
                self.deadline = native
                    .gpu
                    .presentation_deadline()
                    .or_else(|| Some(Instant::now() + Duration::from_millis(16)));
            }
            return Ok(());
        }
        if native.gpu.last_present_skipped() {
            return Err(error("moving scene unexpectedly skipped"));
        }
        self.frame += 1;
        match self.phase {
            Phase::Initial => {
                memory::report("initial")?;
                self.phase = Phase::Warmup;
                self.warmup_start = Some(Instant::now());
                #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
                native.window.focus_window();
                native.request_redraw();
            }
            Phase::Warmup => {
                self.samples.push(elapsed);
                if self.samples.len() < 60 {
                    native.request_redraw();
                } else {
                    self.warmup_elapsed = self.warmup_start.unwrap().elapsed();
                    memory::report("warmup")?;
                    self.phase = Phase::Resize;
                    self.old_extent = [extent.width, extent.height];
                    for size in [(520., 350.), (580., 360.), (540., 340.)] {
                        native.request_resize(size.0, size.1);
                    }
                    native.request_redraw();
                }
            }
            Phase::Resize => {
                // Deliberately request another programmatic size after the
                // synchronized resize frame, before drawing ordinary content.
                self.old_extent = [extent.width, extent.height];
                self.phase = Phase::ResizeAfterSync;
                native.request_resize(560., 350.);
                native.request_redraw();
            }
            Phase::ResizeAfterSync => {
                memory::report("resized")?;
                self.phase = Phase::Idle;
                self.idle_pass_stats = native.gpu.presentation_pass_stats();
                let deadline = native
                    .gpu
                    .maintenance_deadline()
                    .ok_or_else(|| error("idle cleanup not armed"))?;
                #[cfg(target_os = "macos")]
                {
                    // Simulate the visibility policy transition without relying
                    // on another window to cover the native test window.
                    let start = deadline - Duration::from_secs(2);
                    let covered = start + Duration::from_millis(100);
                    native.gpu.set_occluded(true, covered);
                    if native.gpu.maintenance_deadline()
                        != Some(covered + Duration::from_millis(500))
                    {
                        return Err(error("occlusion did not shorten the idle deadline"));
                    }
                    native
                        .gpu
                        .set_occluded(false, covered + Duration::from_millis(200));
                    if native.gpu.maintenance_deadline() != Some(deadline) {
                        return Err(error("short occlusion did not restore the idle deadline"));
                    }
                }
                self.deadline = Some(deadline);
            }
            Phase::AfterIdle => {
                memory::report("idle-recovered")?;
                if native.gpu.maintenance_deadline().is_none() {
                    return Err(error("idle recovery did not rearm cleanup"));
                }
                self.phase = Phase::Hidden;
                native.gpu.prepare_hide();
                #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
                native.window.set_visible(false);
                #[cfg(target_os = "windows")]
                {
                    use windows::Win32::{
                        Foundation::HWND,
                        UI::WindowsAndMessaging::{SW_HIDE, ShowWindow},
                    };
                    let raw_window_handle::RawWindowHandle::Win32(handle) =
                        native.window.window_handle().map_err(error)?.as_raw()
                    else {
                        return Err(error("expected Win32 window"));
                    };
                    // SAFETY: the driver owns this live HWND on the calling thread.
                    unsafe {
                        let _ = ShowWindow(HWND(handle.hwnd.get() as _), SW_HIDE);
                    }
                }
                #[cfg(target_os = "linux")]
                native.window.hide();
                #[cfg(target_os = "macos")]
                {
                    let raw_window_handle::RawWindowHandle::AppKit(handle) =
                        native.window.window_handle().map_err(error)?.as_raw()
                    else {
                        return Err(error("expected AppKit view"));
                    };
                    // SAFETY: the driver owns the view on this main thread for the full probe.
                    let view = unsafe { handle.ns_view.cast::<objc2_app_kit::NSView>().as_ref() };
                    view.window()
                        .ok_or_else(|| error("detached AppKit view"))?
                        .orderOut(None);
                }
                native.gpu.trim_gpu_cache();
                self.deadline = Some(Instant::now() + Duration::from_millis(250));
            }
            Phase::AfterHide => {
                memory::report("hide-recovered")?;
                let (captured_size, pixels) = native
                    .gpu
                    .read_retained_rgba()
                    .map_err(error)?
                    .ok_or_else(|| error("recovery presented without a retained target"))?;
                let width = captured_size[0] as usize;
                let edge = (40 * width + x as usize + 49) * 4;
                if captured_size != [extent.width, extent.height]
                    || pixels.len() != width * captured_size[1] as usize * 4
                    || pixels.get(..4) != Some(&[0, 0, 0, 255])
                    || pixels.get(edge..edge + 4) != Some(&[210, 60, 40, 255])
                {
                    return Err(error(
                        "retained recovery pixels do not match the latest submitted scene",
                    ));
                }
                if self.idle_ready != 0 {
                    return Err(error("idle prefetch produced a readiness redraw"));
                }
                self.samples.sort_unstable();
                let p95 = self.samples[(self.samples.len() * 95).div_ceil(100).saturating_sub(1)];
                let mode = if native.gpu.surface_prefetch_enabled() {
                    "async"
                } else {
                    "sync"
                };
                let backend = match native.window.window_handle().map_err(error)?.as_raw() {
                    raw_window_handle::RawWindowHandle::Wayland(_) => "wayland",
                    raw_window_handle::RawWindowHandle::Xlib(_)
                    | raw_window_handle::RawWindowHandle::Xcb(_) => "x11",
                    raw_window_handle::RawWindowHandle::AppKit(_) => "appkit",
                    raw_window_handle::RawWindowHandle::Win32(_) => "win32",
                    _ => "other",
                };
                let [pending_encoded, pending_reused, pending_abandoned] =
                    native.gpu.pending_frame_stats();
                let ca_pass_stats = native.gpu.presentation_pass_stats();
                let transaction_stats = native.gpu.transaction_stats();
                #[cfg(target_os = "macos")]
                if native.gpu.adapter_info().backend == wgpu::Backend::Metal
                    && !transaction_stats
                        .is_some_and(|stats| stats[0] > 0 && stats[1] > 0 && stats[2] > 0)
                {
                    return Err(error(
                        "transaction sync/immediate/resize-deferral paths were not all exercised",
                    ));
                }
                #[cfg(target_os = "macos")]
                if native.gpu.adapter_info().backend == wgpu::Backend::Metal
                    && !ca_pass_stats.is_some_and(|s| s[0] > 0 && s[1] > 0 && s[3] == s[1])
                {
                    return Err(error(
                        "Metal presentation-pass observation did not complete",
                    ));
                }
                let summary = format!(
                    "surface-lifecycle: PASS mode={mode} backend={backend} frames={} pending={} present_p95_us={} warmup_ms={} idle_ready={} pending_encoded={pending_encoded} pending_reused={pending_reused} pending_abandoned={pending_abandoned} ca_pass_stats={ca_pass_stats:?} transaction_stats={transaction_stats:?}",
                    self.frame,
                    self.pending,
                    p95.as_micros(),
                    self.warmup_elapsed.as_millis(),
                    self.idle_ready
                );
                *self.outcome.lock().unwrap() = Some(Ok(summary));
                self.phase = Phase::Done;
                native.gpu.trim_gpu_cache();
            }
            _ => {}
        }
        Ok(())
    }
}
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
impl ApplicationHandler for Probe {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.native.is_some() || self.phase == Phase::Done {
            return;
        }
        let created = (|| {
            let window: Arc<dyn Window> = Arc::from(
                event_loop
                    .create_window(
                        WindowAttributes::default()
                            .with_title("Plico native surface lifecycle check")
                            .with_surface_size(LogicalSize::new(640., 420.))
                            .with_visible(false),
                    )
                    .map_err(error)?,
            );
            let mut gpu = WgpuWindow::new(window.clone(), false).map_err(error)?;
            configure(&mut gpu, &self.wake)?;
            Ok::<_, CheckError>(Native { window, gpu })
        })();
        match created {
            Ok(native) => {
                native.request_redraw();
                self.native = Some(native);
            }
            Err(error) => self.fail(error),
        }
    }
    fn window_event(&mut self, event_loop: &dyn ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if self.phase == Phase::Done {
            return;
        }
        match event {
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.draw() {
                    self.fail(error);
                }
            }
            WindowEvent::SurfaceResized(size) => {
                if let Some(native) = &mut self.native {
                    native.gpu.resize(size.width, size.height);
                    if self.phase.draws() {
                        native.request_redraw();
                    }
                }
            }
            WindowEvent::CloseRequested => self.fail(error("window closed before completion")),
            _ => {}
        }
    }
    fn proxy_wake_up(&mut self, _: &dyn ActiveEventLoop) {
        if let Some(native) = &self.native
            && native.gpu.take_surface_ready()
        {
            if self.phase.draws() {
                native.request_redraw();
            } else {
                self.idle_ready += 1;
            }
        }
    }
    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.service_deadline();
        if self.phase == Phase::Done {
            event_loop.exit();
            return;
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_wake()));
    }
}
impl Probe {
    fn next_wake(&self) -> Instant {
        self.deadline
            .map_or(self.watchdog, |t| t.min(self.watchdog))
    }
    fn service_deadline(&mut self) {
        if self.phase == Phase::Done {
            return;
        }
        let now = Instant::now();
        if now >= self.watchdog && self.phase != Phase::Done {
            self.fail(error(format!(
                "event-loop progress exceeded 20s in {:?}",
                self.phase
            )));
            return;
        }
        if self.deadline.is_some_and(|deadline| deadline <= now) {
            self.deadline = None;
            if let Some(native) = &mut self.native {
                match self.phase {
                    Phase::Idle => {
                        if let (Some(before), Some(after)) =
                            (self.idle_pass_stats, native.gpu.presentation_pass_stats())
                        {
                            // At most the final armed one-shot may fire after
                            // entering idle. A periodic observer fails this gate.
                            if before[0] != after[0]
                                || before[2] != after[2]
                                || !matches!(after[3].checked_sub(before[3]), Some(0 | 1))
                                || !matches!(after[1].checked_sub(before[1]), Some(0 | 1))
                            {
                                self.fail(error("presentation observer continued while idle"));
                                return;
                            }
                        }
                        native.gpu.maintain(now);
                        if let Some(next) = native.gpu.maintenance_deadline() {
                            if next <= now {
                                self.fail(error("idle maintenance did not advance"));
                                return;
                            }
                            self.deadline = Some(next);
                        } else {
                            if let Err(failure) =
                                check_trimmed_target(&mut native.gpu, "idle-trimmed")
                            {
                                self.fail(failure);
                                return;
                            }
                            self.phase = Phase::AfterIdle;
                            native.request_redraw();
                        }
                    }
                    Phase::Hidden => {
                        if let Err(failure) =
                            check_trimmed_target(&mut native.gpu, "hidden-trimmed")
                        {
                            self.fail(failure);
                            return;
                        }
                        self.phase = Phase::AfterHide;
                        native.gpu.invalidate_presentation();
                        #[cfg(not(any(
                            target_os = "linux",
                            target_os = "macos",
                            target_os = "windows"
                        )))]
                        native.window.set_visible(true);
                        #[cfg(any(
                            target_os = "linux",
                            target_os = "macos",
                            target_os = "windows"
                        ))]
                        native.window.show();
                        #[cfg(not(any(
                            target_os = "linux",
                            target_os = "macos",
                            target_os = "windows"
                        )))]
                        native.window.focus_window();
                        native.request_redraw();
                    }
                    _ => {
                        if self.phase.draws() {
                            native.request_redraw();
                        }
                    }
                }
            }
        }
    }
}

fn check_trimmed_target(gpu: &mut WgpuWindow, phase: &str) -> Result<(), CheckError> {
    if gpu.read_retained_rgba().map_err(error)?.is_some() {
        return Err(error(format!("{phase} still has retained frame pixels")));
    }
    memory::report(phase)
}

#[cfg(not(target_os = "linux"))]
fn configure(gpu: &mut WgpuWindow, wake: &WakeCallback) -> Result<(), CheckError> {
    let adapter = gpu.adapter_info();
    #[cfg(target_os = "macos")]
    if adapter.backend != wgpu::Backend::Metal {
        return Err(error(
            "native macOS surface check requires the Metal backend",
        ));
    }
    println!(
        "surface-adapter: backend={:?} device_type={:?} name={:?}",
        adapter.backend, adapter.device_type, adapter.name
    );
    gpu.set_surface_wake(wake.clone());
    #[cfg(target_os = "macos")]
    if !matches!(
        std::env::var("PLICO_WGPU_ASYNC_SURFACE").ok().as_deref(),
        Some("0" | "false")
    ) && !gpu.surface_prefetch_enabled()
    {
        return Err(error(
            "background acquisition requested but worker unavailable",
        ));
    }
    Ok(())
}
fn main() -> Result<(), CheckError> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let driver = NativeLoop::connect().map_err(error)?;
    memory::report("startup")?;
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let event_loop = EventLoop::builder().build().map_err(error)?;
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let proxy = event_loop.create_proxy();
    #[cfg(target_os = "linux")]
    let thread = std::thread::current();
    let outcome = Arc::new(Mutex::new(None));
    let probe = Probe {
        native: None,
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        wake: driver.wake(),
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        wake: Arc::new(move || proxy.wake_up()),
        #[cfg(target_os = "linux")]
        wake: Arc::new(move || thread.unpark()),
        outcome: outcome.clone(),
        phase: Phase::Initial,
        frame: 0,
        deadline: None,
        watchdog: Instant::now() + Duration::from_secs(20),
        warmup_start: None,
        warmup_elapsed: Duration::ZERO,
        samples: Vec::new(),
        pending: 0,
        idle_ready: 0,
        idle_pass_stats: None,
        old_extent: [0; 2],
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    event_loop.run_app(probe).map_err(error)?;
    #[cfg(target_os = "linux")]
    run_native(probe)?;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    run_native(probe, driver)?;
    let result = outcome
        .lock()
        .unwrap()
        .take()
        .ok_or_else(|| error("event loop ended without a completed check"))?;
    println!("{}", result?);
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn run_native(
    mut probe: Probe,
    #[cfg(any(target_os = "macos", target_os = "windows"))] mut driver: NativeLoop,
) -> Result<(), CheckError> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let key = plico_renderer::platform::initial_window_resource_key(0);
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let window = {
        driver
            .open(
                key,
                plico_renderer::WindowOptions::new()
                    .title("Plico native surface lifecycle check")
                    .initial_inner_size(640, 420),
            )
            .map_err(error)?;
        driver
            .surface_parent(key)
            .ok_or_else(|| error("missing native surface"))?
    };
    #[cfg(target_os = "linux")]
    let window = x11::Drawable::open(640, 420);
    let mut gpu = WgpuWindow::from_host(window.clone(), false).map_err(error)?;
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    configure(&mut gpu, &probe.wake)?;
    #[cfg(target_os = "linux")]
    gpu.set_surface_wake(probe.wake.clone());
    let mut size = window.surface_size();
    probe.native = Some(Native {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        driver,
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        key,
        window: window.clone(),
        gpu,
    });
    while probe.phase != Phase::Done {
        probe.service_deadline();
        let native = probe.native.as_mut().unwrap();
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            native
                .driver
                .dispatch(Some(Duration::ZERO))
                .map_err(error)?;
            native.driver.events(key).unwrap().0.clear();
        }
        let extent = window.surface_size();
        if size != extent {
            native.gpu.resize(extent.width, extent.height);
            size = extent;
        }
        let ready = native.gpu.take_surface_ready();
        if probe.phase.draws()
            && probe.deadline.is_none()
            && (ready || !native.gpu.surface_acquire_pending())
        {
            probe.draw()?;
        } else if probe.phase != Phase::Done {
            if ready {
                probe.idle_ready += 1;
            }
            let delay = probe.next_wake().saturating_duration_since(Instant::now());
            #[cfg(target_os = "linux")]
            std::thread::park_timeout(delay);
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            probe
                .native
                .as_mut()
                .unwrap()
                .driver
                .dispatch(Some(delay))
                .map_err(error)?;
        }
    }
    Ok(())
}
