//! Desktop window hosts for Plico frame sources.

#![warn(missing_docs)]

#[cfg(all(
    target_os = "linux",
    feature = "wgpu",
    not(any(feature = "x11", feature = "wayland"))
))]
compile_error!("enable the x11 or wayland feature to select a Linux window driver");

extern crate self as plico_shell;

// Shell implementation vocabulary. Keep this private: applications consume
// these contracts from plico-renderer instead of a second facade.
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
use plico_renderer::{ColorScheme, ImeState, WHEEL_LINE_DELTA};
#[cfg(test)]
use plico_renderer::{PaintContext, SemanticStates};
use plico_renderer::{
    SemanticAction, SemanticNode, SemanticPopup, SemanticRole, SemanticSnapshot,
    SemanticToggleState,
};

#[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
use plico_renderer::{SemanticCurrent, SemanticSortDirection};

#[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
mod frame_recorder;
pub mod telemetry;

#[cfg(not(target_arch = "wasm32"))]
#[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
pub mod accessibility;
#[cfg(not(target_arch = "wasm32"))]
pub mod app;
#[cfg(not(target_arch = "wasm32"))]
pub mod app_dirs;
#[cfg(all(not(target_arch = "wasm32"), feature = "desktop-integration"))]
pub mod desktop;
pub mod effect;
#[cfg(not(target_arch = "wasm32"))]
pub mod error;
mod persisted_state;
pub use persisted_state::PersistedStatePersistence;
#[cfg(not(target_arch = "wasm32"))]
mod file_watch;
#[cfg(all(target_os = "linux", feature = "linux-dbus"))]
mod linux_preferences;
#[cfg(all(target_os = "macos", feature = "wgpu"))]
mod macos_input;
#[cfg(all(target_os = "macos", feature = "wgpu"))]
mod macos_preferences;
#[cfg(all(target_os = "macos", feature = "wgpu"))]
mod macos_window_frame;
#[cfg(not(target_arch = "wasm32"))]
mod performance_hud;
#[cfg(not(target_arch = "wasm32"))]
pub mod renderer;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub mod shell;
#[cfg(not(target_arch = "wasm32"))]
mod single_instance;
#[cfg(not(target_arch = "wasm32"))]
mod system;
#[cfg(any(test, all(target_os = "macos", feature = "wgpu")))]
mod titlebar_action;
#[cfg(not(target_arch = "wasm32"))]
mod wake_queue;
#[cfg(not(target_arch = "wasm32"))]
pub mod watch;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(all(target_os = "macos", feature = "wgpu"))]
mod window_backdrop;
#[cfg(all(not(target_arch = "wasm32"), feature = "recording"))]
mod window_recording;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod window_renderer;
#[cfg(not(target_arch = "wasm32"))]
mod window_state;
#[cfg(not(target_arch = "wasm32"))]
pub use file_watch::{FileWatchError, FileWatchEvent, FileWatchKind, FileWatcher};
#[cfg(not(target_arch = "wasm32"))]
pub use single_instance::{
    AppActivation, SingleInstance, SingleInstanceError, SingleInstanceOutcome,
};

#[cfg(not(target_arch = "wasm32"))]
pub use app::{
    DesktopServices, EmbeddedViewHost, EventLoopOptions, ExtensionContext, FrameSourceFactory,
    RunOutcome, ShellExtension, run_window, run_windows,
};
#[cfg(not(target_arch = "wasm32"))]
pub use app_dirs::{AppDirectories, AppDirectoryConfig};
pub use effect::{
    CapabilityId, ClipboardContent, ClipboardImage, ContextMenuItem, ContextMenuRequest,
    DialogFilter, EFFECT_PROTOCOL_VERSION, EffectCompletion, EffectDispatch, EffectErrorCode,
    EffectExecutor, EffectId, EffectOp, EffectPayload, EffectQueue, EffectRequest, EffectResult,
    EffectScope, EffectTapeEntry, MenuPosition, MessageDialogButtons, MessageDialogLevel,
    MessageDialogRequest, MethodId, NotificationRequest, OpenDialogRequest, PickDirectoryRequest,
    RecordingEffectExecutor, ReplayEffectExecutor, SaveDialogRequest, WindowResourceKey,
    initial_window_resource_key,
};
#[cfg(not(target_arch = "wasm32"))]
pub use error::{Error, Result};
#[cfg(not(target_arch = "wasm32"))]
pub use raw_window_handle;
#[cfg(not(target_arch = "wasm32"))]
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub use shell::Shell;
#[cfg(not(target_arch = "wasm32"))]
pub use window_state::WindowStatePersistence;

#[cfg(not(target_arch = "wasm32"))]
pub mod window_frame;

#[cfg(all(
    feature = "global-hotkeys",
    any(target_os = "linux", target_os = "windows", target_os = "macos")
))]
pub mod hotkeys;
