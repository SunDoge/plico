//! Stable operation identifiers for the serialized host-effect protocol.
//!
//! This is a Rust wire protocol, not a C ABI.

/// Wire schema version for serialized effect requests and completions.
pub const EFFECT_PROTOCOL_VERSION: u16 = 13;

/// Read text from the system clipboard.
pub const CLIPBOARD_READ: crate::effect::EffectOp = crate::effect::EffectOp::new(1, 1);
/// Write text to the system clipboard.
pub const CLIPBOARD_WRITE: crate::effect::EffectOp = crate::effect::EffectOp::new(1, 2);
/// Read text, HTML, image, file-list and requested named clipboard formats.
pub const CLIPBOARD_READ_CONTENT: crate::effect::EffectOp = crate::effect::EffectOp::new(1, 3);
/// Write a rich clipboard payload.
pub const CLIPBOARD_WRITE_CONTENT: crate::effect::EffectOp = crate::effect::EffectOp::new(1, 4);
/// Discover portable clipboard format names without fetching their payloads.
pub const CLIPBOARD_LIST_FORMATS: crate::effect::EffectOp = crate::effect::EffectOp::new(1, 5);
/// Clear the clipboard only while its current contents belong to this application.
pub const CLIPBOARD_CLEAR_IF_OWNED: crate::effect::EffectOp = crate::effect::EffectOp::new(1, 6);
/// Create a native window.
pub const WINDOW_CREATE: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 1);
/// Close a native window.
pub const WINDOW_CLOSE: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 2);
/// Change native maximized state.
pub const WINDOW_SET_MAXIMIZED: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 3);
/// Change a native window title.
pub const WINDOW_SET_TITLE: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 4);
/// Minimize a native window.
pub const WINDOW_MINIMIZE: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 5);
/// Begin native interactive window dragging.
pub const WINDOW_START_DRAGGING: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 6);
/// Show a hidden or surface-released native window.
pub const WINDOW_SHOW: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 7);
/// Change native fullscreen state.
pub const WINDOW_SET_FULLSCREEN: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 8);
/// Enable or disable native window-manager decorations.
pub const WINDOW_SET_DECORATIONS: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 9);
/// Change the stacking level of a native window.
pub const WINDOW_SET_LEVEL: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 10);
/// Show a native context menu.
pub const CONTEXT_MENU_SHOW: crate::effect::EffectOp = crate::effect::EffectOp::new(3, 1);
/// Resolve platform application directories.
pub const APP_DIRS_RESOLVE: crate::effect::EffectOp = crate::effect::EffectOp::new(4, 1);
/// Show an open-file dialog.
pub const DIALOG_OPEN: crate::effect::EffectOp = crate::effect::EffectOp::new(5, 1);
/// Show a save-file dialog.
pub const DIALOG_SAVE: crate::effect::EffectOp = crate::effect::EffectOp::new(5, 2);
/// Show a directory picker.
pub const DIALOG_PICK_DIRECTORY: crate::effect::EffectOp = crate::effect::EffectOp::new(5, 3);
/// Show a platform message dialog.
pub const DIALOG_MESSAGE: crate::effect::EffectOp = crate::effect::EffectOp::new(5, 4);
/// Publish a desktop notification.
pub const NOTIFICATION_SHOW: crate::effect::EffectOp = crate::effect::EffectOp::new(6, 1);
/// Request orderly application termination.
pub const APPLICATION_EXIT: crate::effect::EffectOp = crate::effect::EffectOp::new(7, 1);
/// Request orderly shutdown followed by process relaunch.
pub const APPLICATION_RELAUNCH: crate::effect::EffectOp = crate::effect::EffectOp::new(7, 2);

/// Request an informational window attention indicator.
pub const WINDOW_REQUEST_ATTENTION: crate::effect::EffectOp = crate::effect::EffectOp::new(2, 10);
/// Open an external URL through the platform browser handler.
pub const OPEN_URL: crate::effect::EffectOp = crate::effect::EffectOp::new(8, 1);
/// Play semantic haptic feedback, respecting the device settings.
pub const DEVICE_HAPTIC: crate::effect::EffectOp = crate::effect::EffectOp::new(9, 1);
