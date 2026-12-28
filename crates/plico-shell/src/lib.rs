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
#[cfg(all(test, not(target_arch = "wasm32")))]
use plico_renderer::PaintContext;
#[cfg(all(test, native_system_services))]
use plico_renderer::SemanticStates;
#[cfg(fallback_host)]
use plico_renderer::{ColorScheme, ImeState, WHEEL_LINE_DELTA};
#[cfg(not(target_arch = "wasm32"))]
use plico_renderer::{
    SemanticAction, SemanticNode, SemanticPopup, SemanticRole, SemanticSnapshot,
    SemanticToggleState,
};

#[cfg(native_system_services)]
use plico_renderer::{SemanticCurrent, SemanticSortDirection};

#[cfg(all(feature = "profiling", not(target_arch = "wasm32")))]
mod frame_recorder;
pub mod telemetry;

#[cfg(native_system_services)]
pub mod accessibility;
#[cfg(not(target_arch = "wasm32"))]
pub mod app;
#[cfg(all(not(target_arch = "wasm32"), feature = "desktop-integration"))]
pub mod desktop;
#[cfg(not(target_arch = "wasm32"))]
pub mod error;
#[cfg(all(not(target_arch = "wasm32"), feature = "file-watch"))]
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
mod persisted_state;
#[cfg(not(target_arch = "wasm32"))]
pub mod renderer;
#[cfg(fallback_host)]
pub mod shell;
#[cfg(all(not(target_arch = "wasm32"), feature = "single-instance"))]
mod single_instance;
#[cfg(not(target_arch = "wasm32"))]
mod system;
#[cfg(any(test, all(target_os = "macos", feature = "wgpu")))]
mod titlebar_action;
#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "file-watch", feature = "single-instance")
))]
mod wake_queue;
#[cfg(all(not(target_arch = "wasm32"), feature = "file-watch"))]
pub mod watch;
#[cfg(all(target_os = "macos", feature = "wgpu"))]
mod window_backdrop;
#[cfg(all(not(target_arch = "wasm32"), feature = "recording"))]
mod window_recording;
#[cfg(fallback_host)]
mod window_renderer;
#[cfg(not(target_arch = "wasm32"))]
mod window_state;
#[cfg(all(not(target_arch = "wasm32"), feature = "file-watch"))]
pub use file_watch::{FileWatchError, FileWatchEvent, FileWatchKind, FileWatcher};
#[cfg(all(not(target_arch = "wasm32"), feature = "single-instance"))]
pub use single_instance::{
    AppActivation, SingleInstance, SingleInstanceError, SingleInstanceOutcome,
};

#[cfg(not(target_arch = "wasm32"))]
pub use self::{persisted_state::PersistedStatePersistence, window_state::WindowStatePersistence};
#[cfg(not(target_arch = "wasm32"))]
pub use app::{
    DesktopServices, EmbeddedViewHost, EventLoopOptions, ExtensionContext, FrameSourceFactory,
    RunOutcome, ShellExtension, run_window, run_windows,
};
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
pub use plico_platform::app_dirs::{self, AppDirectories, AppDirectoryConfig};
pub use plico_platform::effect;
#[cfg(not(target_arch = "wasm32"))]
pub use raw_window_handle;
#[cfg(fallback_host)]
pub use shell::Shell;

#[cfg(not(target_arch = "wasm32"))]
pub mod window_frame;

#[cfg(all(desktop_target, feature = "global-hotkeys"))]
pub mod hotkeys;
