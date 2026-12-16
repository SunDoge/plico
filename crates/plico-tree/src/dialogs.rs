//! Native, window-owned dialogs. Start them on an event (for example a click)
//! and keep the returned handle in view state. The host wakes the view on completion.

use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use crate::Ui;
pub use plico_renderer::platform::{
    DialogFilter, EffectErrorCode, MessageDialogButtons, MessageDialogLevel, MessageDialogRequest,
    OpenDialogRequest, PickDirectoryRequest, SaveDialogRequest,
};
use plico_renderer::platform::{EffectPayload, EffectResult};

#[derive(Debug, PartialEq, Eq, snafu::Snafu)]
#[snafu(display("{code:?}: {message}"))]
pub struct DialogError {
    pub code: EffectErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogChoice {
    Ok,
    Yes,
    No,
    Cancel,
}

pub(crate) type PendingDialog = (EffectPayload, Sender<EffectResult>);
type Decode<T> = fn(EffectResult) -> Result<T, DialogError>;

/// A single native dialog result. Default is idle. Dropping the handle discards
/// the answer without dismissing the system window.
pub struct NativeDialog<T> {
    pending: Option<(Receiver<EffectResult>, Decode<T>)>,
}

impl<T> Default for NativeDialog<T> {
    fn default() -> Self {
        Self { pending: None }
    }
}

impl<T> NativeDialog<T> {
    /// True until the answer has been collected, including when it is ready.
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Read once without blocking. Returns None while waiting or idle.
    pub fn take(&mut self) -> Option<Result<T, DialogError>> {
        let (rx, decode) = self.pending.as_ref()?;
        let answer = match rx.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(failure("dialog request discarded")),
            Ok(EffectResult::Error { code, message }) => Err(DialogError { code, message }),
            Ok(result) => decode(result),
        };
        self.pending = None;
        Some(answer)
    }
}

fn failure(message: &str) -> DialogError {
    DialogError {
        code: EffectErrorCode::PlatformFailure,
        message: message.into(),
    }
}

fn choice(result: EffectResult) -> Result<DialogChoice, DialogError> {
    match result {
        EffectResult::Cancelled => Ok(DialogChoice::Cancel),
        EffectResult::DialogMessage(value) => match value.as_str() {
            "ok" => Ok(DialogChoice::Ok),
            "yes" => Ok(DialogChoice::Yes),
            "no" => Ok(DialogChoice::No),
            "cancel" => Ok(DialogChoice::Cancel),
            _ => Err(failure("unknown dialog button")),
        },
        _ => Err(failure("expected a message dialog result")),
    }
}

fn paths(result: EffectResult) -> Result<Option<Vec<String>>, DialogError> {
    match result {
        EffectResult::Cancelled => Ok(None),
        EffectResult::DialogPaths(paths) => Ok(paths),
        _ => Err(failure("expected a file dialog result")),
    }
}

fn path(result: EffectResult) -> Result<Option<String>, DialogError> {
    match paths(result)? {
        None => Ok(None),
        Some(mut paths) if paths.len() == 1 => Ok(paths.pop()),
        _ => Err(failure("expected one selected path")),
    }
}

impl Ui<'_> {
    fn native_dialog<T>(&mut self, payload: EffectPayload, decode: Decode<T>) -> NativeDialog<T> {
        let (tx, rx) = channel();
        self.tree.pending_dialogs.push_back((payload, tx));
        NativeDialog {
            pending: Some((rx, decode)),
        }
    }

    /// Show an informational system message. Ignore the handle if no reply is needed.
    pub fn alert(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> NativeDialog<DialogChoice> {
        self.message_dialog(MessageDialogRequest {
            title: Some(title.into()),
            message: message.into(),
            level: MessageDialogLevel::Info,
            buttons: MessageDialogButtons::Ok,
        })
    }

    /// Ask for confirmation. Only an explicit OK returns true.
    ///
    /// ```
    /// use plico_tree::prelude::*;
    /// #[derive(Default)]
    /// struct Editor { discard: NativeDialog<bool>, draft: String }
    /// impl TreeView for Editor {
    ///     #[component]
    ///     fn show(&mut self, ui: &mut Ui<'_>) {
    ///         if let Some(Ok(true)) = self.discard.take() {
    ///             self.draft.clear();
    ///         }
    ///         if button("Discard").show(ui).clicked() && !self.discard.is_pending() {
    ///             self.discard = ui.confirm("Discard changes?", "This cannot be undone.");
    ///         }
    ///     }
    /// }
    /// ```
    pub fn confirm(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> NativeDialog<bool> {
        self.native_dialog(
            EffectPayload::DialogMessage(MessageDialogRequest {
                title: Some(title.into()),
                message: message.into(),
                level: MessageDialogLevel::Info,
                buttons: MessageDialogButtons::OkCancel,
            }),
            |result| match choice(result)? {
                DialogChoice::Ok => Ok(true),
                DialogChoice::Cancel => Ok(false),
                _ => Err(failure("expected OK or Cancel")),
            },
        )
    }

    /// Customize severity and standard system buttons.
    pub fn message_dialog(&mut self, request: MessageDialogRequest) -> NativeDialog<DialogChoice> {
        self.native_dialog(EffectPayload::DialogMessage(request), choice)
    }

    /// Select existing files. Set multiple for multi-selection. Cancellation returns Ok(None).
    pub fn open_files(&mut self, request: OpenDialogRequest) -> NativeDialog<Option<Vec<String>>> {
        self.native_dialog(EffectPayload::DialogOpen(request), paths)
    }

    /// Choose a destination without writing it. Cancellation returns Ok(None).
    pub fn save_file(&mut self, request: SaveDialogRequest) -> NativeDialog<Option<String>> {
        self.native_dialog(EffectPayload::DialogSave(request), path)
    }

    /// Select a folder. Cancellation returns Ok(None).
    pub fn pick_directory(
        &mut self,
        request: PickDirectoryRequest,
    ) -> NativeDialog<Option<String>> {
        self.native_dialog(EffectPayload::DialogPickDirectory(request), path)
    }
}
