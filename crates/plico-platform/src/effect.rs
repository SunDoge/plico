//! Versioned, typed protocol for low-frequency native side effects.
//!
//! Render mutations deliberately do not use this channel. Effects are OS
//! interactions whose outcomes must be recorded to make a session replayable.

#![warn(missing_docs)]

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::app_dirs::AppDirectories;
use crate::window::{WindowCommand, WindowOptions};

/// Wire schema version for serialized effect requests and completions.
pub use crate::effect_protocol::EFFECT_PROTOCOL_VERSION;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
/// Request identifier unique within one runtime session.
pub struct EffectId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "camelCase")]
/// Lifetime and routing domain of an effect.
pub enum EffectScope {
    /// Effect belongs to the complete application runtime.
    Runtime,
    /// Effect belongs to one native window.
    Window(WindowResourceKey),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
/// Stable numeric identifier for an effect capability family.
pub struct CapabilityId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
/// Stable method identifier within a capability.
pub struct MethodId(pub u16);

/// Open operation key. Built-ins reserve low capability ids; third-party
/// crates receive stable ids through the application's generated registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectOp {
    /// Capability family.
    pub capability: CapabilityId,
    /// Method within the capability.
    pub method: MethodId,
}

impl EffectOp {
    /// Construct an operation key from its stable numeric components.
    pub const fn new(capability: u32, method: u16) -> Self {
        Self {
            capability: CapabilityId(capability),
            method: MethodId(method),
        }
    }
}

/// Reserved operation identifiers implemented by the standard desktop host.
pub mod builtin {
    pub use crate::effect_protocol::*;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Optional logical-window position for a context menu.
pub struct MenuPosition {
    /// Horizontal position in logical pixels.
    pub x: i32,
    /// Vertical position in logical pixels.
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
/// Declarative item in a native context menu tree.
pub enum ContextMenuItem {
    /// Selectable command item.
    Item {
        /// Stable application identifier returned on selection.
        id: String,
        /// User-visible label.
        label: String,
        /// Whether the item accepts selection.
        #[serde(default = "default_true")]
        enabled: bool,
        /// Whether the platform draws a check mark.
        #[serde(default)]
        checked: bool,
    },
    /// A command representing either state of a checkbox.
    Checkbox {
        /// Stable application identifier returned on selection.
        id: String,
        /// User-visible label.
        label: String,
        /// Whether the item accepts selection.
        #[serde(default = "default_true")]
        enabled: bool,
        /// Current state. Applications update it using the chosen command.
        #[serde(default)]
        checked: bool,
    },
    /// Command with optional presentation and accessibility details.
    Command(Box<ContextMenuCommand>),
    /// Non-interactive visual separator.
    Separator,
    /// Nested submenu.
    Submenu {
        /// User-visible submenu label.
        label: String,
        /// Child menu items.
        items: Vec<ContextMenuItem>,
    },
}

/// The mark shown beside a command.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MenuMark {
    /// A command with no toggle state.
    #[default]
    None,
    /// A checkbox, either checked or unchecked.
    Checkbox(bool),
    /// A radio option, either selected or unselected.
    Radio(bool),
}

impl MenuMark {
    /// Whether the command's mark is on.
    pub fn checked(self) -> bool {
        matches!(self, Self::Checkbox(true) | Self::Radio(true))
    }
}

/// Keyboard information for a menu presenter. The application owns its
/// window-wide binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuShortcut {
    /// Platform-formatted label.
    pub label: String,
    /// Logical key name, when available for toolkit menu tracking.
    pub key: Option<String>,
    /// Whether Control is required.
    pub control: bool,
    /// Whether Alt or Option is required.
    pub alt: bool,
    /// Whether Shift is required.
    pub shift: bool,
    /// Whether Super, Windows or Command is required.
    pub meta: bool,
}

/// Presentation and selection information for a platform menu command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextMenuCommand {
    /// Stable application identifier returned on selection.
    pub id: String,
    /// Accessible name and primary label.
    pub label: String,
    /// Whether the item accepts selection.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Optional check or radio state.
    #[serde(default)]
    pub mark: MenuMark,
    /// Secondary line displayed with the label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    /// Contextual help.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    /// Key shown beside the command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<MenuShortcut>,
}

impl ContextMenuCommand {
    /// Create an enabled command; call `.into()` to use it as a menu item.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            enabled: true,
            mark: MenuMark::None,
            subtitle: None,
            tooltip: None,
            shortcut: None,
        }
    }
    /// Change whether this command can be chosen.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    /// Add a radio or checkbox state.
    pub fn mark(mut self, mark: MenuMark) -> Self {
        self.mark = mark;
        self
    }
    /// Add a subtitle.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        let subtitle = subtitle.into();
        self.subtitle = (!subtitle.is_empty()).then_some(subtitle);
        self
    }
    /// Add contextual help.
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        let tooltip = tooltip.into();
        self.tooltip = (!tooltip.is_empty()).then_some(tooltip);
        self
    }
    /// Display the supplied keyboard binding.
    pub fn shortcut(mut self, shortcut: impl Into<MenuShortcut>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }
}

impl From<ContextMenuCommand> for ContextMenuItem {
    fn from(command: ContextMenuCommand) -> Self {
        Self::Command(Box::new(command))
    }
}

/// Uniform borrowed view of both legacy and annotated platform commands.
#[derive(Clone, Copy)]
pub struct MenuCommandRef<'a> {
    /// Stable selection identifier.
    pub id: &'a str,
    /// Primary label.
    pub label: &'a str,
    /// Whether the command accepts selection.
    pub enabled: bool,
    /// Optional check or radio state.
    pub mark: MenuMark,
    /// Optional detail carried by an annotated command.
    pub details: Option<&'a ContextMenuCommand>,
}

impl ContextMenuItem {
    /// Return the command data for a selectable menu item.
    pub fn as_command(&self) -> Option<MenuCommandRef<'_>> {
        match self {
            Self::Item {
                id,
                label,
                enabled,
                checked,
            }
            | Self::Checkbox {
                id,
                label,
                enabled,
                checked,
            } => {
                let mark = if *checked || matches!(self, Self::Checkbox { .. }) {
                    MenuMark::Checkbox(*checked)
                } else {
                    MenuMark::None
                };
                Some(MenuCommandRef {
                    id,
                    label,
                    enabled: *enabled,
                    mark,
                    details: None,
                })
            }
            Self::Command(command) => Some(MenuCommandRef {
                id: &command.id,
                label: &command.label,
                enabled: command.enabled,
                mark: command.mark,
                details: Some(command),
            }),
            Self::Separator | Self::Submenu { .. } => None,
        }
    }
}

const fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Request to show a native context menu.
pub struct ContextMenuRequest {
    /// Window that owns the menu.
    pub window_id: WindowResourceKey,
    /// Explicit logical position, or current pointer position when absent.
    pub position: Option<MenuPosition>,
    /// The given X coordinate anchors the trailing edge in a right-to-left menu.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub right_to_left: bool,
    /// Whether a keyboard trigger starts at the first or last enabled entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard_focus: Option<MenuKeyboardFocus>,
    /// Root menu items.
    pub items: Vec<ContextMenuItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Initial focus for a menu opened from the keyboard.
pub enum MenuKeyboardFocus {
    /// Highlight the first enabled entry.
    First,
    /// Highlight the last enabled entry.
    Last,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Payload for creating a native window.
pub struct WindowCreateRequest {
    /// Initial native window options.
    pub options: WindowOptions,
}

/// Type-level family marker for native window resources.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum WindowResource {}

/// Full-width generational identity of one native window resource.
pub type WindowResourceKey = crate::ResourceKey<WindowResource>;

/// Predict the initial SlotMap keys allocated by the shell before it starts
/// the already-constructed root frame sources.
pub const fn initial_window_resource_key(index: usize) -> WindowResourceKey {
    match WindowResourceKey::from_parts(index as u32 + 1, 1) {
        Some(key) => key,
        None => panic!("initial window resource index exceeds u32"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// One file-type filter shown by a platform dialog.
pub struct DialogFilter {
    /// User-visible filter name.
    pub name: String,
    /// Extensions without leading dots.
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Options for choosing one or more existing files.
pub struct OpenDialogRequest {
    /// Optional native dialog title.
    #[serde(default)]
    pub title: Option<String>,
    /// Optional initial directory.
    #[serde(default)]
    pub directory: Option<String>,
    /// File-type filters shown to the user.
    #[serde(default)]
    pub filters: Vec<DialogFilter>,
    /// Whether more than one file may be selected.
    #[serde(default)]
    pub multiple: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Options for choosing a destination file.
pub struct SaveDialogRequest {
    /// Optional native dialog title.
    #[serde(default)]
    pub title: Option<String>,
    /// Optional initial directory.
    #[serde(default)]
    pub directory: Option<String>,
    /// Suggested file name.
    #[serde(default)]
    pub default_name: Option<String>,
    /// File-type filters shown to the user.
    #[serde(default)]
    pub filters: Vec<DialogFilter>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Options for choosing an existing directory.
pub struct PickDirectoryRequest {
    /// Optional native dialog title.
    #[serde(default)]
    pub title: Option<String>,
    /// Optional initial directory.
    #[serde(default)]
    pub directory: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Severity communicated by a native message dialog.
pub enum MessageDialogLevel {
    #[default]
    /// Informational message.
    Info,
    /// Warning that does not necessarily prevent continuation.
    Warning,
    /// Error requiring user attention.
    Error,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Standard platform button arrangement for a message dialog.
pub enum MessageDialogButtons {
    #[default]
    /// Acknowledge only.
    Ok,
    /// Acknowledge or cancel.
    OkCancel,
    /// Positive or negative answer.
    YesNo,
    /// Positive, negative, or cancelled answer.
    YesNoCancel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Request to show a native modal message dialog.
pub struct MessageDialogRequest {
    /// Optional native dialog title.
    #[serde(default)]
    pub title: Option<String>,
    /// User-visible message body.
    pub message: String,
    /// Visual severity.
    #[serde(default)]
    pub level: MessageDialogLevel,
    /// Standard platform button arrangement.
    #[serde(default)]
    pub buttons: MessageDialogButtons,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Request to publish a system notification.
pub struct NotificationRequest {
    /// Notification title.
    pub title: String,
    /// Optional notification body.
    #[serde(default)]
    pub body: Option<String>,
    /// Optional platform-specific icon name or path.
    #[serde(default)]
    pub icon: Option<String>,
    /// Whether notification sounds should be suppressed.
    #[serde(default)]
    pub silent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// One RGBA8 image representation of clipboard content.
pub struct ClipboardImage {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Row-major RGBA pixels, exactly `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// A clipboard payload carrying text, HTML, named formats, an image or file paths.
///
/// Native clipboards cannot always publish every representation at once. A
/// writer picks the richest supported family in this order: file list, image,
/// rich text (HTML and named formats alongside plain text), then plain text.
/// Read named formats by requesting their names via `ClipboardReadFormats`.
pub struct ClipboardContent {
    /// Plain UTF-8 text.
    #[serde(default)]
    pub text: Option<String>,
    /// HTML fragment. When present, `text` is used as the plain-text fallback.
    #[serde(default)]
    pub html: Option<String>,
    /// Additional representations keyed by MIME type.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub formats: BTreeMap<String, Vec<u8>>,
    /// Decoded RGBA8 image.
    #[serde(default)]
    pub image: Option<ClipboardImage>,
    /// Absolute native file paths.
    #[serde(default)]
    pub files: Vec<String>,
}

impl ClipboardContent {
    /// Whether the payload offers no representations. An empty string is a representation.
    pub fn is_empty(&self) -> bool {
        self.text.is_none()
            && self.html.is_none()
            && self.image.is_none()
            && self.files.is_empty()
            && self.formats.is_empty()
    }
}

/// Tactile feedback for a UI interaction. Ports MyGO device.go (MIT, 2b2ff53d).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HapticFeedback {
    /// Moving to a new selection, for example a wheel tick.
    Selection,
    /// A light impact.
    Light,
    /// A medium impact.
    Medium,
    /// A heavy impact.
    Heavy,
    /// A successful action.
    Success,
    /// A warning notification.
    Warning,
    /// An unsuccessful action.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
/// Typed payload for a built-in or application-defined effect operation.
pub enum EffectPayload {
    /// Read system clipboard text.
    ClipboardRead,
    /// Write system clipboard text.
    ClipboardWrite {
        /// Text to write.
        text: String,
    },
    /// Clear the current selection only if this process owns it. Losing ownership is a successful no-op.
    ClipboardClearIfOwned,
    /// Enumerate portable clipboard format names without reading payloads.
    ClipboardListFormats,
    /// Read the standard text, HTML, image and file representations.
    ClipboardReadContent,
    /// Read the standard representations and the requested MIME types.
    ClipboardReadFormats {
        /// Additional MIME types to read.
        formats: Vec<String>,
    },
    /// Write a rich clipboard payload.
    ClipboardWriteContent(ClipboardContent),
    /// Create a native window.
    WindowCreate(WindowCreateRequest),
    /// Control an existing native window.
    WindowControl {
        /// Explicit target. Omitting it addresses the window hosting the frame source.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        window_id: Option<WindowResourceKey>,
        /// Native operation to apply.
        command: WindowCommand,
    },
    /// Request tactile feedback on the hosting device.
    Haptic {
        /// Semantic feedback kind.
        feedback: HapticFeedback,
    },
    /// Open a URL through the platform browser handler.
    OpenUrl {
        /// URL requested by the producer.
        url: String,
    },
    /// Show a native context menu.
    ContextMenuShow(ContextMenuRequest),
    /// Return already-resolved application directories through the effect protocol.
    AppDirsResolve(AppDirectories),
    /// Show an open-file dialog.
    DialogOpen(OpenDialogRequest),
    /// Show a save-file dialog.
    DialogSave(SaveDialogRequest),
    /// Show a directory picker.
    DialogPickDirectory(PickDirectoryRequest),
    /// Show a native message dialog.
    DialogMessage(MessageDialogRequest),
    /// Publish a desktop notification.
    NotificationShow(NotificationRequest),
    /// Request orderly termination of the complete application.
    ApplicationExit,
    /// Request orderly termination followed by process relaunch.
    ApplicationRelaunch,
    /// Opaque application-defined payload interpreted by a registered executor.
    Extension {
        /// Registered extension operation.
        op: EffectOp,
        /// Capability-specific encoded payload.
        bytes: Vec<u8>,
    },
    /// Preserved invalid request that must complete with a typed error.
    Invalid {
        /// Operation the caller attempted.
        op: EffectOp,
        /// Boundary validation error.
        message: String,
    },
}

impl EffectPayload {
    /// Address the window hosting the frame source.
    pub fn window(command: WindowCommand) -> Self {
        Self::WindowControl {
            window_id: None,
            command,
        }
    }

    /// Return the stable operation key represented by this payload.
    pub const fn op(&self) -> EffectOp {
        match self {
            Self::ClipboardRead => builtin::CLIPBOARD_READ,
            Self::ClipboardClearIfOwned => builtin::CLIPBOARD_CLEAR_IF_OWNED,
            Self::ClipboardListFormats => builtin::CLIPBOARD_LIST_FORMATS,
            Self::ClipboardWrite { .. } => builtin::CLIPBOARD_WRITE,
            Self::ClipboardReadContent | Self::ClipboardReadFormats { .. } => {
                builtin::CLIPBOARD_READ_CONTENT
            }
            Self::ClipboardWriteContent(_) => builtin::CLIPBOARD_WRITE_CONTENT,
            Self::WindowCreate(_) => builtin::WINDOW_CREATE,
            Self::WindowControl {
                command: WindowCommand::Close,
                ..
            } => builtin::WINDOW_CLOSE,
            Self::WindowControl {
                command: WindowCommand::SetMaximized(_) | WindowCommand::ToggleMaximized,
                ..
            } => builtin::WINDOW_SET_MAXIMIZED,
            Self::WindowControl {
                command: WindowCommand::SetFullscreen(_) | WindowCommand::ToggleFullscreen,
                ..
            } => builtin::WINDOW_SET_FULLSCREEN,
            Self::WindowControl {
                command: WindowCommand::SetTitle(_) | WindowCommand::RestoreTitle,
                ..
            } => builtin::WINDOW_SET_TITLE,
            Self::WindowControl {
                command: WindowCommand::SetDecorations(_),
                ..
            } => builtin::WINDOW_SET_DECORATIONS,
            Self::WindowControl {
                command: WindowCommand::SetWindowLevel(_),
                ..
            } => builtin::WINDOW_SET_LEVEL,
            Self::WindowControl {
                command: WindowCommand::Minimize,
                ..
            } => builtin::WINDOW_MINIMIZE,
            Self::WindowControl {
                command: WindowCommand::StartDragging,
                ..
            } => builtin::WINDOW_START_DRAGGING,
            Self::WindowControl {
                command: WindowCommand::Show,
                ..
            } => builtin::WINDOW_SHOW,
            Self::WindowControl {
                command: WindowCommand::RequestAttention,
                ..
            } => builtin::WINDOW_REQUEST_ATTENTION,
            Self::Haptic { .. } => builtin::DEVICE_HAPTIC,
            Self::OpenUrl { .. } => builtin::OPEN_URL,
            Self::ContextMenuShow(_) => builtin::CONTEXT_MENU_SHOW,
            Self::AppDirsResolve(_) => builtin::APP_DIRS_RESOLVE,
            Self::DialogOpen(_) => builtin::DIALOG_OPEN,
            Self::DialogSave(_) => builtin::DIALOG_SAVE,
            Self::DialogPickDirectory(_) => builtin::DIALOG_PICK_DIRECTORY,
            Self::DialogMessage(_) => builtin::DIALOG_MESSAGE,
            Self::NotificationShow(_) => builtin::NOTIFICATION_SHOW,
            Self::ApplicationExit => builtin::APPLICATION_EXIT,
            Self::ApplicationRelaunch => builtin::APPLICATION_RELAUNCH,
            Self::Extension { op, .. } | Self::Invalid { op, .. } => *op,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// One effect submitted by a frame source at a frame boundary.
pub struct EffectRequest {
    /// Session-unique request identifier.
    pub id: EffectId,
    /// Runtime or window lifetime owning the effect.
    pub scope: EffectScope,
    /// Typed operation payload.
    pub payload: EffectPayload,
}

impl EffectRequest {
    /// Pair a result with this request's original routing and replay keys.
    pub fn reply(&self, result: EffectResult) -> EffectCompletion {
        EffectCompletion {
            id: self.id,
            op: self.payload.op(),
            result,
        }
    }
}

/// Allocate local request IDs and stage effects until the host drains them.
#[derive(Debug, Default)]
pub struct EffectQueue {
    next: u32,
    pending: VecDeque<EffectRequest>,
}

impl EffectQueue {
    /// Stage an effect with runtime scope and return its completion ID.
    pub fn push(&mut self, payload: EffectPayload) -> EffectId {
        self.next = self.next.checked_add(1).expect("effect IDs exhausted");
        let id = EffectId(self.next);
        self.pending.push_back(EffectRequest {
            id,
            scope: EffectScope::Runtime,
            payload,
        });
        id
    }

    /// Take the next request in submission order.
    pub fn pop(&mut self) -> Option<EffectRequest> {
        self.pending.pop_front()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Stable machine-readable reason an effect did not succeed.
pub enum EffectErrorCode {
    /// Host does not implement the operation on this platform.
    Unsupported,
    /// Payload failed boundary validation.
    InvalidRequest,
    /// Platform API failed after accepting the request.
    PlatformFailure,
    /// Deterministic replay did not match its recorded tape.
    ReplayDiverged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
/// Typed completion value returned by an effect executor.
pub enum EffectResult {
    /// Successful operation with no value.
    Unit,
    /// Clipboard contents, or `None` when no text is available.
    ClipboardText(Option<String>),
    /// Advertised portable clipboard format names in source order, without duplicates.
    ClipboardFormats(Vec<String>),
    /// Rich clipboard contents; missing fields were absent or unreadable.
    ClipboardContent(ClipboardContent),
    /// Selected context-menu item identifier, or `None` when dismissed.
    ContextMenuSelection(Option<String>),
    /// Resolved platform application directories.
    AppDirectories(AppDirectories),
    /// Newly-created native window resource.
    Window(WindowResourceKey),
    /// Selected paths, or `None` when the dialog was dismissed.
    DialogPaths(Option<Vec<String>>),
    /// Platform-independent identifier of the selected message button.
    DialogMessage(String),
    /// Operation was explicitly cancelled.
    Cancelled,
    /// Operation failed with a stable code and diagnostic message.
    Error {
        /// Machine-readable failure category.
        code: EffectErrorCode,
        /// Human-readable diagnostic, not intended for control flow.
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Completion routed back to the source that submitted an effect.
pub struct EffectCompletion {
    /// Original request identifier.
    pub id: EffectId,
    /// Operation key, retained to validate routing and replay.
    pub op: EffectOp,
    /// Typed result.
    pub result: EffectResult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Immediate outcome of submitting an effect to an executor.
pub enum EffectDispatch {
    /// Executor completed synchronously.
    Complete(EffectCompletion),
    /// Completion will arrive asynchronously at a later frame boundary.
    Pending,
}

/// Host implementation capable of executing typed desktop effects.
pub trait EffectExecutor {
    /// Submit one request without blocking the UI thread.
    fn submit(&mut self, request: EffectRequest) -> EffectDispatch;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
/// Ordered request/completion item used for deterministic recording and replay.
pub enum EffectTapeEntry {
    /// Submitted effect request.
    Request(EffectRequest),
    /// Corresponding effect completion.
    Completion(EffectCompletion),
}

/// Executor decorator that records requests and synchronous completions.
///
/// Asynchronous completions must be appended explicitly with
/// [`Self::record_completion`] when they return to the host.
pub struct RecordingEffectExecutor<E> {
    inner: E,
    tape: Vec<EffectTapeEntry>,
}

impl<E> RecordingEffectExecutor<E> {
    /// Wrap an executor with an initially empty tape.
    pub fn new(inner: E) -> Self {
        Self {
            inner,
            tape: Vec::new(),
        }
    }

    /// Append an asynchronous completion received from the wrapped executor.
    pub fn record_completion(&mut self, completion: EffectCompletion) {
        self.tape.push(EffectTapeEntry::Completion(completion));
    }

    /// Borrow the ordered recording accumulated so far.
    pub fn tape(&self) -> &[EffectTapeEntry] {
        &self.tape
    }
}

impl<E: EffectExecutor> EffectExecutor for RecordingEffectExecutor<E> {
    fn submit(&mut self, request: EffectRequest) -> EffectDispatch {
        self.tape.push(EffectTapeEntry::Request(request.clone()));
        let dispatch = self.inner.submit(request);
        if let EffectDispatch::Complete(completion) = &dispatch {
            self.tape
                .push(EffectTapeEntry::Completion(completion.clone()));
        }
        dispatch
    }
}

/// Deterministic executor that consumes a previously recorded effect tape.
pub struct ReplayEffectExecutor {
    tape: VecDeque<EffectTapeEntry>,
}

impl ReplayEffectExecutor {
    /// Construct a replay executor from ordered request/completion entries.
    pub fn new(tape: impl IntoIterator<Item = EffectTapeEntry>) -> Self {
        Self {
            tape: tape.into_iter().collect(),
        }
    }

    /// Whether every recorded entry has been consumed.
    pub fn is_finished(&self) -> bool {
        self.tape.is_empty()
    }

    fn divergence(request: &EffectRequest, message: impl Into<String>) -> EffectDispatch {
        EffectDispatch::Complete(request.reply(EffectResult::Error {
            code: EffectErrorCode::ReplayDiverged,
            message: message.into(),
        }))
    }
}

impl EffectExecutor for ReplayEffectExecutor {
    fn submit(&mut self, request: EffectRequest) -> EffectDispatch {
        let Some(EffectTapeEntry::Request(expected)) = self.tape.pop_front() else {
            return Self::divergence(&request, "effect tape ended before request");
        };
        if expected != request {
            return Self::divergence(
                &request,
                format!("expected {expected:?}, received {request:?}"),
            );
        }
        match self.tape.pop_front() {
            Some(EffectTapeEntry::Completion(completion)) => EffectDispatch::Complete(completion),
            Some(entry) => Self::divergence(
                &request,
                format!("expected completion after request, found {entry:?}"),
            ),
            None => EffectDispatch::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotated_and_legacy_menu_items_are_both_valid_on_the_wire() {
        let legacy: ContextMenuItem = serde_json::from_value(serde_json::json!({
            "kind": "item", "id": "copy", "label": "Copy"
        }))
        .unwrap();
        let plain = legacy.as_command().unwrap();
        assert!(plain.enabled);
        assert!(plain.details.is_none());
        let annotated: ContextMenuItem = ContextMenuCommand::new("export", "Export")
            .subtitle("Keep vector text")
            .mark(MenuMark::Radio(true))
            .into();
        let json = serde_json::to_value(&annotated).unwrap();
        assert_eq!(json["kind"], "command");
        assert_eq!(json["subtitle"], "Keep vector text");
        assert_eq!(
            serde_json::from_value::<ContextMenuItem>(json).unwrap(),
            annotated
        );
    }

    fn read(id: u32) -> EffectRequest {
        EffectRequest {
            id: EffectId(id),
            scope: EffectScope::Window(initial_window_resource_key(0)),
            payload: EffectPayload::ClipboardRead,
        }
    }

    #[test]
    fn builtin_operation_ids_are_stable() {
        assert_eq!(builtin::CLIPBOARD_READ, EffectOp::new(1, 1));
        assert_eq!(builtin::WINDOW_MINIMIZE, EffectOp::new(2, 5));
        assert_eq!(builtin::WINDOW_START_DRAGGING, EffectOp::new(2, 6));
        assert_eq!(builtin::WINDOW_SHOW, EffectOp::new(2, 7));
        assert_eq!(builtin::WINDOW_SET_DECORATIONS, EffectOp::new(2, 9));
        assert_eq!(builtin::WINDOW_SET_LEVEL, EffectOp::new(2, 10));
        assert_eq!(builtin::CONTEXT_MENU_SHOW, EffectOp::new(3, 1));
        assert_eq!(builtin::APP_DIRS_RESOLVE, EffectOp::new(4, 1));
        assert_eq!(builtin::DIALOG_OPEN, EffectOp::new(5, 1));
        assert_eq!(builtin::DIALOG_MESSAGE, EffectOp::new(5, 4));
        assert_eq!(builtin::NOTIFICATION_SHOW, EffectOp::new(6, 1));
        assert_eq!(builtin::APPLICATION_EXIT, EffectOp::new(7, 1));
        assert_eq!(builtin::APPLICATION_RELAUNCH, EffectOp::new(7, 2));
        assert_eq!(builtin::DEVICE_HAPTIC, EffectOp::new(9, 1));
    }

    #[test]
    fn clipboard_format_requests_keep_standard_clipboard_wire_compatibility() {
        let legacy = serde_json::json!({
            "text": "plain",
            "html": null,
            "image": null,
            "files": [],
        });
        let mut content = serde_json::from_value::<ClipboardContent>(legacy.clone()).unwrap();
        assert_eq!(serde_json::to_value(&content).unwrap(), legacy);
        content
            .formats
            .insert("text/markdown".into(), b"**plain**".to_vec());
        let json = serde_json::to_value(&content).unwrap();
        assert_eq!(
            serde_json::from_value::<ClipboardContent>(json).unwrap(),
            content
        );

        let payload = EffectPayload::ClipboardReadFormats {
            formats: vec!["text/markdown".into()],
        };
        assert_eq!(payload.op(), EffectPayload::ClipboardReadContent.op());
        let json = serde_json::to_value(&payload).unwrap();
        assert_eq!(
            serde_json::from_value::<EffectPayload>(json).unwrap(),
            payload
        );
    }

    #[test]
    fn clipboard_discovery_has_a_separate_operation_and_accepts_empty_offers() {
        let request = EffectPayload::ClipboardListFormats;
        assert_eq!(request.op(), EffectOp::new(1, 5));
        assert_ne!(request.op(), EffectPayload::ClipboardReadContent.op());
        for formats in [vec![], vec!["text/html".into(), "text/plain".into()]] {
            let reply = EffectResult::ClipboardFormats(formats);
            let wire = serde_json::to_vec(&reply).unwrap();
            assert_eq!(
                serde_json::from_slice::<EffectResult>(&wire).unwrap(),
                reply
            );
        }
    }

    #[test]
    fn existing_explicit_window_payloads_keep_their_wire_shape() {
        let window_id = initial_window_resource_key(0);
        let json = serde_json::json!({
            "kind": "windowControl",
            "window_id": window_id,
            "command": "close",
        });
        let payload = serde_json::from_value::<EffectPayload>(json.clone()).unwrap();
        assert_eq!(
            payload,
            EffectPayload::WindowControl {
                window_id: Some(window_id),
                command: WindowCommand::Close
            }
        );
        assert_eq!(payload.op(), builtin::WINDOW_CLOSE);
        assert_eq!(serde_json::to_value(payload).unwrap(), json);

        let current = EffectPayload::window(WindowCommand::RestoreTitle);
        assert_eq!(current.op(), builtin::WINDOW_SET_TITLE);
        let json = serde_json::to_value(&current).unwrap();
        assert!(json.get("window_id").is_none());
        assert_eq!(
            serde_json::from_value::<EffectPayload>(json).unwrap(),
            current
        );
    }

    #[test]
    fn window_resource_keys_preserve_both_slotmap_halves() {
        let key = WindowResourceKey::from_parts(0xffff_fffe, 0xffff_ffff).unwrap();
        assert_eq!(WindowResourceKey::from_packed(key.into_packed()), Some(key));
        assert!(WindowResourceKey::from_parts(0, 1).is_none());
        assert!(WindowResourceKey::from_parts(1, 2).is_none());
    }

    #[test]
    fn replay_rejects_a_different_request() {
        let mut replay = ReplayEffectExecutor::new([EffectTapeEntry::Request(read(1))]);
        let EffectDispatch::Complete(completion) = replay.submit(read(2)) else {
            panic!("divergence must complete with an error")
        };
        assert!(matches!(
            completion.result,
            EffectResult::Error {
                code: EffectErrorCode::ReplayDiverged,
                ..
            }
        ));
    }
}
