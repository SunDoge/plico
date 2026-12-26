//! Desktop window host for Plico Tree, with native launchers, capture and
//! recording, and desktop services through plico-shell.
/// Typed application services and task helpers, enabled by the `app-host` feature.
#[cfg(feature = "app-host")]
pub use plico_app_host::{HostService, Services, TreeServiceApp, TreeServiceView, tasks};
pub use plico_renderer::testing;
#[cfg(not(target_arch = "wasm32"))]
pub use plico_renderer::zoom::{ZoomController, ZoomSource};
#[cfg(all(target_os = "linux", any(feature = "wayland", feature = "x11")))]
pub use plico_wgpu::with_private_gpu_queue;

#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-host"))]
mod capture;
#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-host"))]
pub use capture::{
    CaptureError, CaptureOptions, CaptureProfile, CaptureReuseStats, CaptureSession,
    CaptureViewport, CapturedFrame, GoldenError, GoldenTolerance, PixelDiff, capture,
};

#[cfg(not(target_arch = "wasm32"))]
pub use plico_platform::{
    app_dirs::{AppDirectories, AppDirectoryConfig},
    preferences::{Preferences, PreferencesError},
};
#[cfg(all(target_os = "linux", feature = "linux-webview"))]
pub use plico_shell::app::linux_webview;
#[cfg(all(target_os = "macos", feature = "macos-webview"))]
pub use plico_shell::app::macos_webview;
#[cfg(all(target_os = "windows", feature = "windows-webview"))]
pub use plico_shell::app::windows_webview;
#[cfg(all(target_os = "linux", feature = "x11-clipboard"))]
pub use plico_shell::app::x11_clipboard::{WriteError as X11ClipboardWriteError, X11Clipboard};
#[cfg(not(target_arch = "wasm32"))]
pub use plico_shell::{EmbeddedViewHost, Error as DesktopError};
/// Low-level access to the native driver used by the default Windows host.
#[cfg(all(target_os = "windows", feature = "gpu-host"))]
pub use plico_window_win32 as win32;

pub use plico_renderer::platform::{
    ClipboardContent, ClipboardImage, EffectCompletion, EffectPayload, EffectQueue, EffectRequest,
    EmbeddedViewKey, EmbeddedViewPlacement, NotificationRequest, WindowBackground,
    WindowResourceKey, initial_window_resource_key,
};

pub use plico_renderer::{
    FrameBudgetSample, KeyEvent, WakeCallback, WindowCommand, WindowIcon, WindowLevel,
    WindowOptions, WindowResizeEdges,
};

/// Launch with all compiled desktop services. Use [run_tree_with_services] to restrict them.
/// Non-opaque window backgrounds leave the frame clear wherever the view
/// does not paint its own content.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_tree<V: plico_tree::TreeView + 'static>(
    view: V,
    options: WindowOptions,
) -> Result<(), DesktopError> {
    run_tree_with_services(view, options, DesktopServices::full())
}

/// Launch a tree with explicit host capabilities. Use DesktopServices::full()
/// when the application needs the entire desktop integration surface.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_tree_with_services<V: plico_tree::TreeView + 'static>(
    view: V,
    options: WindowOptions,
    services: DesktopServices,
) -> Result<(), DesktopError> {
    // run_source creates an event loop without persistence extensions. Custom
    // hosts using TreeSource::new / with_clock keep both checkpoint hooks.
    let mut source =
        plico_tree::TreeSource::transient_with_clock(view, plico::SystemClock::default());
    if options.background.requires_alpha() {
        source = source.with_transparent_background();
    }
    services.run_source(source, options)
}

#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-host"))]
mod preview;
#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-host"))]
pub use preview::{
    MotionBlur, PreviewError, PreviewScenario, PreviewSource, PreviewStep, PreviewViewport,
};

/// Versioned recipe plans with assertions, fixture events and checkpoint captures.
#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-host"))]
pub mod recipe;

/// Optional tray, native-menu and actionable-notification services.
#[cfg(all(not(target_arch = "wasm32"), feature = "desktop-integration"))]
pub use plico_shell::desktop;
#[cfg(all(
    feature = "global-hotkeys",
    any(target_os = "linux", target_os = "windows", target_os = "macos")
))]
pub use plico_shell::hotkeys;
#[cfg(all(not(target_arch = "wasm32"), feature = "single-instance"))]
pub use plico_shell::{AppActivation, SingleInstance, SingleInstanceError, SingleInstanceOutcome};
#[cfg(not(target_arch = "wasm32"))]
pub use plico_shell::{DesktopServices, PersistedStatePersistence, WindowStatePersistence};
/// Native frame source launch and event-loop integrations.
#[cfg(not(target_arch = "wasm32"))]
pub use plico_shell::{
    EventLoopOptions, ExtensionContext, FrameSourceFactory, RunOutcome, ShellExtension,
    run_window as run_source, run_windows,
};
#[cfg(all(not(target_arch = "wasm32"), feature = "file-watch"))]
pub use plico_shell::{FileWatchError, FileWatchEvent, FileWatchKind, FileWatcher, watch};
