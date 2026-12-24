//! Desktop event-loop selection and shared frame source services.

#![warn(missing_docs)]

use futures_util::stream::{FuturesUnordered, Stream};
#[cfg(not(target_os = "macos"))]
use plico_renderer::source::WheelDeltaMode;
use slotmap::{Key as SlotMapKey, KeyData, SlotMap};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use snafu::ResultExt;
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
#[cfg(any(
    test,
    not(any(target_os = "linux", target_os = "windows", target_os = "macos"))
))]
use std::sync::Mutex;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Instant;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::application::ApplicationHandler;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::cursor::{Cursor, CursorIcon};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::event::{ButtonSource, ElementState, MouseScrollDelta, TouchPhase, WindowEvent};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use winit::window::{
    ImeCapabilities, ImeEnableRequest, ImeRequest, ImeRequestData, ImeSurroundingText,
    ResizeDirection, UserAttentionType, WindowId,
};

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
#[cfg(any(test, feature = "open-url"))]
use plico_renderer::platform::allowed_external_url;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
use raw_window_handle::RawWindowHandle;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
mod native_drag {
    pub(super) mod preview;
}
use crate::WindowResourceKey;
use crate::performance_hud::{HudMetrics, HudSource, PerformanceHud};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use crate::shell::Shell;
use plico_renderer::NativeDragRequest;
use plico_renderer::platform::window_lifecycle::{
    WindowCapabilities, WindowIntent, WindowLifecycle, WindowPresence,
};
#[cfg(any(
    not(any(target_os = "linux", target_os = "windows", target_os = "macos")),
    test
))]
use plico_renderer::source::ImeEvent;
use plico_renderer::source::{
    AppLifecycleEvent, ClipboardRequest, EventResponse, FrameSource, FrameStats, Modifiers, Point,
    PointerButton, PointerEvent, PointerId, PointerPhase, PointerProperties, SemanticAction,
    SemanticRole, UiEvent, WakeCallback, WindowCommand, WindowMetrics, WindowOptions,
};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use plico_renderer::{
    platform::window_lifecycle::WindowEffect,
    source::{GestureEvent, KeyEvent, KeyPhase, WheelEvent},
    style::CursorStyle,
};

#[cfg(all(target_os = "macos", feature = "wgpu"))]
mod appkit_menu;
#[cfg(any(feature = "clipboard", all(target_os = "linux", feature = "wayland")))]
mod clipboard;
mod effects;
mod embedded_views;
mod event;
mod services;
pub use services::DesktopServices;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod event_translate;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod gpu_recovery;
#[cfg(all(
    target_os = "linux",
    any(feature = "x11-clipboard", feature = "linux-webview")
))]
mod gtk_thread;
#[cfg(all(target_os = "linux", feature = "wgpu"))]
#[cfg(feature = "dialogs")]
pub(crate) mod wayland_message;
#[cfg(all(target_os = "linux", feature = "x11-clipboard"))]
pub mod x11_clipboard;
pub use embedded_views::EmbeddedViewHost;
mod extension_context;
mod extensions;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod ime;
mod input;
mod lifecycle;
#[cfg(all(target_os = "linux", feature = "linux-webview"))]
pub mod linux_webview;
#[cfg(all(target_os = "macos", feature = "macos-webview"))]
pub mod macos_webview;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod multi_window;
#[cfg(all(
    any(target_os = "linux", target_os = "windows", target_os = "macos"),
    feature = "wgpu"
))]
mod native;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod native_drag;
#[cfg(any(target_os = "windows", target_os = "linux"))]
mod popup_window;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod redraw;
#[cfg(any(
    all(target_os = "macos", feature = "macos-webview"),
    all(target_os = "linux", feature = "linux-webview"),
    all(target_os = "windows", feature = "windows-webview")
))]
mod webview_host;
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod window_event;
#[cfg(all(target_os = "windows", feature = "windows-webview"))]
pub mod windows_webview;

pub use extensions::ShellExtension;

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use event_translate::{
    CUSTOM_DECORATION_RESIZE_BORDER, FrameWake, WakeSchedule, WindowWake, allowed_external_url,
    button_mask, button_source_properties, committed_key_text, gesture_phase, ime_client_changed,
    ime_cursor_rect, ime_hint_and_purpose, key_location, logical_key_name,
    modifiers as translate_modifiers, ms, physical_key_name, pointer_button,
    pointer_kind_properties, pointer_navigation_key, pointer_source_properties, presentation_work,
    resize_direction_at, scheduled_frame_wake, unconsumed_key_text, update_present_retry,
    window_capabilities,
};

type ModalEffectFuture = Pin<Box<dyn Future<Output = crate::EffectCompletion>>>;

slotmap::new_key_type! {
    struct WindowSlotKey;
}

struct PendingWindowEffect {
    id: crate::EffectId,
    op: crate::EffectOp,
    options: WindowOptions,
}

struct CallbackWaker(WakeCallback);

impl Wake for CallbackWaker {
    fn wake(self: Arc<Self>) {
        (self.0)();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        (self.0)();
    }
}

/// Application state shared by the native desktop hosts.
pub struct App {
    services: DesktopServices,
    window_key: WindowResourceKey,
    source: Box<dyn FrameSource>,
    embedded_views: Option<embedded_views::EmbeddedViews>,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    state: Option<Shell>,
    window_options: WindowOptions,
    window_title: Option<String>,
    window_metrics: WindowMetrics,
    modifiers: Modifiers,
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    pending_window_drag: Option<(PointerId, Point)>,
    #[cfg(all(any(target_os = "windows", target_os = "linux"), feature = "wgpu"))]
    last_titlebar_click: Option<(Instant, Point)>,
    pointer_buttons: u32,
    pointer_position: Point,
    pointer_states: HashMap<PointerId, (Point, u32, PointerProperties)>,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    ime_requested: bool,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    ime_enabled: bool,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    outgoing_drag: Option<native_drag::OutgoingDrag>,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    incoming_drags: HashMap<winit::data_transfer::DataTransferId, native_drag::IncomingDrag>,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    ime_composing: bool,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    ime_state: Option<crate::ImeState>,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    startup_error: Arc<Mutex<Option<crate::Error>>>,
    /// EMA per-frame stage timings, reported to the source for a perf overlay.
    frame_stats: FrameStats,
    /// A configure can make the first acquire transiently fail. Static apps do
    /// not otherwise produce another frame, so allow exactly one recovery
    /// redraw without spinning forever while a window is occluded.
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    present_retry_pending: bool,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    gpu_recovery: gpu_recovery::GpuRecovery,
    #[cfg(feature = "clipboard")]
    clipboard: Option<Box<dyn clipboard::Backend>>,
    #[cfg(all(
        target_os = "linux",
        feature = "wgpu",
        any(feature = "clipboard", feature = "wayland")
    ))]
    selection: Option<clipboard::native::Client>,
    pending_windows: Vec<PendingWindowEffect>,
    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        feature = "wgpu"
    ))]
    native_host: Option<Box<native::Services>>,
    pending_window_commands: Vec<(crate::WindowResourceKey, WindowCommand)>,
    pending_extension_effects: Vec<crate::EffectRequest>,
    pending_modal_effects: FuturesUnordered<ModalEffectFuture>,
    effect_completions: std::cell::OnceCell<(
        Sender<crate::EffectCompletion>,
        Receiver<crate::EffectCompletion>,
    )>,
    wake_callback: Option<WakeCallback>,
    close_requested: bool,
    application_exit_requested: bool,
    application_relaunch_requested: bool,
    lifecycle: WindowLifecycle,
    force_semantics: bool,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    scheduled_frame_deadline: Option<Instant>,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    skipped_present_deadline: Option<Instant>,
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    multi_click_settings: Option<plico_renderer::source::MultiClickSettings>,
    hud_metrics: Option<Rc<RefCell<HudMetrics>>>,
    inline_hud: Option<PerformanceHud>,
    #[cfg(feature = "recording")]
    recording: crate::window_recording::WindowRecording,
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
impl ApplicationHandler for App {
    fn resumed(&mut self, _event_loop: &dyn ActiveEventLoop) {
        self.skipped_present_deadline = None;
        if let Some(shell) = self.state.as_mut() {
            shell.renderer.invalidate_presentation();
            if self.embedded_views.is_some() {
                shell.window().request_redraw();
            }
        }
        self.dispatch_event(UiEvent::AppLifecycle(AppLifecycleEvent::Resumed));
    }

    fn suspended(&mut self, _event_loop: &dyn ActiveEventLoop) {
        if let Some(views) = &mut self.embedded_views {
            views.hide();
            if views.sync_tab_stops(self.source.as_mut())
                && let Some(shell) = self.state.as_mut()
            {
                shell.publish_semantics(self.source.semantic_snapshot());
            }
        }
        if let Some(shell) = self.state.as_mut() {
            shell.renderer.trim_gpu_cache();
        }
        self.dispatch_event(UiEvent::AppLifecycle(AppLifecycleEvent::Suspended));
    }

    fn memory_warning(&mut self, _event_loop: &dyn ActiveEventLoop) {
        if let Some(shell) = self.state.as_mut() {
            shell.tcx.clear_caches();
            shell.renderer.trim_gpu_cache();
        }
        self.dispatch_event(UiEvent::AppLifecycle(AppLifecycleEvent::MemoryWarning));
    }

    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.ensure_surface(event_loop);
    }

    fn destroy_surfaces(&mut self, _event_loop: &dyn ActiveEventLoop) {
        if self.embedded_views.take().is_some() {
            self.source.set_embedded_view_underlays(&[]);
            self.source.set_embedded_view_tab_stops(&[]);
        }
        self.source.set_gpu_context(None);
        self.gpu_recovery = Default::default();
        self.state = None;
    }

    fn proxy_wake_up(&mut self, _event_loop: &dyn ActiveEventLoop) {
        let _ = self.drain_proxy_wake_up();
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.handle_window_event(event_loop, window_id, event) {
            self.redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        if std::mem::take(&mut self.close_requested) && !self.source.close_requested() {
            self.destroy_surfaces(event_loop);
            event_loop.exit();
            return;
        }
        if self.application_exit_requested || self.application_relaunch_requested {
            event_loop.exit();
            return;
        }
        // A reactive source keeps the redraw loop spinning at vsync while it has
        // pending rAF work; a static source idles (ControlFlow::Wait) until a
        // resize/close.
        let mut schedule = WakeSchedule::default();
        schedule.add(self.service_frame_wake(event_loop, Instant::now()));
        event_loop.set_control_flow(schedule.control_flow());
    }
}

/// One winit event loop routing events to independent native windows.
/// Each window owns its own frame source, input state, surface and renderer.
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
struct MultiWindowApp {
    services: DesktopServices,
    pending: Vec<App>,
    windows: HashMap<WindowId, App>,
    /// Windows intentionally closed to the tray on platforms such as Wayland,
    /// where an existing native window cannot be made invisible. Their frame
    /// sources stay alive and a fresh native surface is created when shown.
    hidden_windows: HashMap<WindowResourceKey, App>,
    window_resources: SlotMap<WindowSlotKey, ()>,
    performance_hud: Option<(WindowResourceKey, WindowResourceKey)>,
    startup_errors: Vec<Arc<Mutex<Option<crate::Error>>>>,
    factory: Option<FrameSourceFactory>,
    wake: WakeCallback,
    extensions: Vec<Box<dyn ShellExtension>>,
    extensions_initialized: bool,
    extensions_shutdown: bool,
    extension_error: Arc<Mutex<Option<crate::Error>>>,
    force_semantics: bool,
    relaunch_requested: Arc<AtomicBool>,
}

/// Event-loop services exposed to optional shell extensions.
///
/// Typed window keys keep platform extensions independent of the backend.
pub struct ExtensionContext<'a> {
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    host: ContextHost<'a>,
    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        feature = "wgpu"
    ))]
    host: &'a mut native::Desktop,
    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        not(feature = "wgpu")
    ))]
    host: &'a mut std::convert::Infallible,
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
struct ContextHost<'a> {
    windows: &'a mut HashMap<WindowId, App>,
    hidden_windows: &'a mut HashMap<WindowResourceKey, App>,
    event_loop: &'a dyn ActiveEventLoop,
}
/// Factory used to create a frame source for dynamically requested windows.
pub type FrameSourceFactory =
    Rc<dyn Fn(WindowResourceKey, &WindowOptions) -> Result<Box<dyn FrameSource>, String>>;

#[cfg(any(
    test,
    not(any(target_os = "linux", target_os = "windows", target_os = "macos"))
))]
fn find_window_by_key<'a>(
    windows: impl Iterator<Item = &'a mut App>,
    window_key: WindowResourceKey,
) -> Option<&'a mut App> {
    windows.into_iter().find(|app| app.window_key == window_key)
}

fn apply_window_command(app: &mut App, command: WindowCommand) {
    // These commands also apply to logical windows with no native surface.
    match &command {
        WindowCommand::Close => app.close_requested = true,
        WindowCommand::SetWindowLevel(level) => app.window_options.window_level = *level,
        WindowCommand::SetTitlebarOverlay(value) => app.window_options.titlebar_overlay = *value,
        WindowCommand::SetDecorations(decorations) => app.window_options.decorations = *decorations,
        WindowCommand::SetTitle(title) => app.window_title = Some(title.clone()),
        WindowCommand::RestoreTitle => app.window_title = None,
        _ => {}
    }
    #[cfg(all(
        any(target_os = "linux", target_os = "windows", target_os = "macos"),
        feature = "wgpu"
    ))]
    if matches!(
        command,
        WindowCommand::SetTitle(_) | WindowCommand::RestoreTitle
    ) {
        app.sync_native_accessibility_title();
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    if let Some(shell) = app.state.as_mut() {
        apply_surface_command(shell, &app.window_title, &app.window_options, command);
        return;
    }
    if app.lifecycle.presence() == WindowPresence::SurfaceReleased {
        match command {
            WindowCommand::SetMaximized(value) => app.window_options.maximized = value,
            WindowCommand::ToggleMaximized => {
                app.window_options.maximized = !app.window_options.maximized;
            }
            WindowCommand::SetFullscreen(value) => app.window_options.fullscreen = value,
            WindowCommand::ToggleFullscreen => {
                app.window_options.fullscreen = !app.window_options.fullscreen;
            }
            _ => {}
        }
    }
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn apply_surface_command(
    shell: &mut Shell,
    title: &Option<String>,
    options: &WindowOptions,
    command: WindowCommand,
) {
    match command {
        WindowCommand::Minimize => {
            shell.renderer.prepare_hide();
            shell.window().set_minimized(true);
        }
        WindowCommand::SetMaximized(maximized) => shell.window().set_maximized(maximized),
        WindowCommand::ToggleMaximized => shell.window().set_maximized(!shell.is_maximized()),
        WindowCommand::SetWindowLevel(level) => shell.set_window_level(level),
        WindowCommand::SetFullscreen(fullscreen) => shell.set_fullscreen(fullscreen),
        WindowCommand::ToggleFullscreen => {
            shell.set_fullscreen(shell.window().fullscreen().is_none())
        }
        WindowCommand::SetTitle(_) | WindowCommand::RestoreTitle => {
            let title = title.as_deref().unwrap_or(&options.title);
            shell.set_title(title);
        }
        WindowCommand::RequestAttention => shell
            .window()
            .request_user_attention(Some(UserAttentionType::Informational)),
        WindowCommand::SetDecorations(decorations) => {
            shell.set_decorations(decorations, options.corner_radius);
        }
        WindowCommand::StartDragging => {
            shell.start_window_drag();
        }
        // MultiWindowApp owns transitions that change native surface presence.
        WindowCommand::Close | WindowCommand::Show | WindowCommand::SetTitlebarOverlay(_) => {}
    }
}

/// Native integrations for a group of windows sharing one event loop.
#[derive(Default)]
pub struct EventLoopOptions {
    /// Creates extra windows requested by frame sources.
    pub factory: Option<FrameSourceFactory>,
    /// Services started and shut down with the event loop.
    pub extensions: Vec<Box<dyn ShellExtension>>,
}

impl EventLoopOptions {
    /// Restore the given window's placement and attach app state persistence.
    /// Apps call this once before launch, passing the initial window's options.
    pub fn persist_app(
        &mut self,
        directories: &crate::AppDirectoryConfig,
        window: crate::WindowResourceKey,
        options: &mut WindowOptions,
    ) {
        if let Some(dirs) = crate::AppDirectories::resolve(directories, "") {
            self.extensions
                .push(Box::new(crate::PersistedStatePersistence::new(
                    dirs.data_dir.join("persisted-state.plico"),
                )));
            self.extensions
                .push(Box::new(crate::WindowStatePersistence::restore(
                    dirs.data_dir.join("window-state.json"),
                    window,
                    options,
                )));
        }
    }
}

/// Run one frame source with compiled services. Use [DesktopServices::run_source] to restrict them.
pub fn run_window(source: impl FrameSource + 'static, options: WindowOptions) -> crate::Result<()> {
    DesktopServices::full().run_source(source, options)
}

/// Run independent windows on one native event loop. The factory and
/// extensions in `options` share that loop with the initial windows.
/// Use [DesktopServices::run_windows] to select services explicitly.
pub fn run_windows(
    windows: Vec<(Box<dyn FrameSource>, WindowOptions)>,
    options: EventLoopOptions,
) -> crate::Result<RunOutcome> {
    DesktopServices::full().run_windows(windows, options)
}

impl DesktopServices {
    /// Launch one frame source with this service set.
    pub fn run_source<S: FrameSource + 'static>(
        self,
        source: S,
        options: WindowOptions,
    ) -> crate::Result<()> {
        let services = if S::may_request_screenshots() {
            self.with_source_screenshots()
        } else {
            self
        };
        services
            .launch(
                vec![(Box::new(source), options)],
                EventLoopOptions::default(),
            )
            .map(|_| ())
    }

    /// Launch frame sources with only the registered shell services.
    pub fn run_windows(
        self,
        windows: Vec<(Box<dyn FrameSource>, WindowOptions)>,
        options: EventLoopOptions,
    ) -> crate::Result<RunOutcome> {
        // Erased sources and the window factory can introduce new requesters.
        self.with_source_screenshots().launch(windows, options)
    }

    fn launch(
        self,
        windows: Vec<(Box<dyn FrameSource>, WindowOptions)>,
        options: EventLoopOptions,
    ) -> crate::Result<RunOutcome> {
        if windows.is_empty() {
            return Ok(RunOutcome::Exit);
        }
        let _tracing = crate::telemetry::init_tracing();
        #[cfg(feature = "profiling")]
        let _frame_recorder = crate::frame_recorder::start();
        let _telemetry_export = crate::telemetry::ExportOnDrop;
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "wgpu"
        ))]
        {
            native::run(windows, options, self)
        }
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            not(feature = "wgpu")
        ))]
        {
            let _ = options;
            Err(crate::Error::Renderer {
                message: "Native windows require the wgpu feature".into(),
            })
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        {
            run_winit(windows, options, self)
        }
    }
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn run_winit(
    windows: Vec<(Box<dyn FrameSource>, WindowOptions)>,
    options: EventLoopOptions,
    services: DesktopServices,
) -> crate::Result<RunOutcome> {
    let event_loop: EventLoop = {
        let _span =
            tracing::trace_span!(target: "plico::perf::startup", "startup.event_loop").entered();
        EventLoop::new().context(crate::error::CreateEventLoopSnafu)?
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let wake: WakeCallback = std::sync::Arc::new(move || proxy.wake_up());
    let apps = windows
        .into_iter()
        .map(|(source, options)| {
            let mut app = App::with_services(source, options, services);
            app.set_wake_callback(wake.clone());
            app
        })
        .collect();
    let relaunch_requested = Arc::new(AtomicBool::new(false));
    let app = MultiWindowApp::new(
        apps,
        options.factory,
        wake,
        options.extensions,
        relaunch_requested.clone(),
    );
    let errors = app.startup_errors.clone();
    let extension_error = app.extension_error.clone();
    event_loop
        .run_app(app)
        .context(crate::error::RunEventLoopSnafu)?;
    for error in errors {
        if let Some(error) = error.lock().expect("startup error mutex poisoned").take() {
            return Err(error);
        }
    }
    if let Some(error) = extension_error
        .lock()
        .expect("extension error mutex poisoned")
        .take()
    {
        return Err(error);
    }
    Ok(if relaunch_requested.load(Ordering::Acquire) {
        RunOutcome::Relaunch
    } else {
        RunOutcome::Exit
    })
}

/// Reason the native multi-window event loop terminated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    /// All windows closed or the application requested normal termination.
    Exit,
    /// The application requested shutdown followed by process relaunch.
    Relaunch,
}

#[cfg(test)]
mod tests;
