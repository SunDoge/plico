//! Platform contracts shared by Plico runtimes, backend shells, and extensions.

#![warn(missing_docs)]

pub mod accessibility;
pub use plico_platform::app_dirs;
pub mod color;
pub use plico_platform::effect;
pub use plico_platform::embedded_view::{EmbeddedViewKey, EmbeddedViewPlacement};
pub mod event;
pub mod floating;
pub mod service;
pub mod widget;
pub use plico_platform::ResourceKey;
pub use plico_platform::allowed_external_url;
pub use plico_platform::{window, window_lifecycle};

pub use app_dirs::{AppDirectories, AppDirectoryConfig};
pub use color::RgbaColor;
pub use effect::{
    CapabilityId, ClipboardContent, ClipboardImage, ContextMenuItem, ContextMenuRequest,
    DialogFilter, EFFECT_PROTOCOL_VERSION, EffectCompletion, EffectDispatch, EffectErrorCode,
    EffectExecutor, EffectId, EffectOp, EffectPayload, EffectQueue, EffectRequest, EffectResult,
    EffectScope, EffectTapeEntry, MenuPosition, MessageDialogButtons, MessageDialogLevel,
    MessageDialogRequest, MethodId, NotificationRequest, OpenDialogRequest, PickDirectoryRequest,
    RecordingEffectExecutor, ReplayEffectExecutor, SaveDialogRequest, WindowCreateRequest,
    WindowResourceKey, initial_window_resource_key,
};
pub use event::*;
pub use floating::{
    FloatingAlign, FloatingAnchor, FloatingNodeKey, FloatingPlacement, FloatingPosition,
    FloatingResolvedPosition, FloatingSide, resolve_floating_position,
};
pub use service::{HostService, HostServiceContext};
pub use window::{
    WindowBackground, WindowCommand, WindowInputMode, WindowLevel, WindowOptions, WindowResizeEdges,
};
pub use window_lifecycle::{
    WindowCapabilities, WindowEffect, WindowIntent, WindowLifecycle, WindowPresence,
};
