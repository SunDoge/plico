#[cfg(all(target_os = "linux", feature = "wgpu", feature = "linux-dbus"))]
pub(crate) mod wayland_dialog;

#[cfg(all(target_os = "linux", feature = "wgpu"))]
pub(crate) fn failed(error: impl std::fmt::Display) -> crate::EffectResult {
    crate::EffectResult::Error {
        code: crate::EffectErrorCode::PlatformFailure,
        message: error.to_string(),
    }
}

#[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
use crate::NotificationRequest;

use std::future::Future;
use std::path::Path;

use rfd::{AsyncFileDialog, AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel};
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub(crate) use winit::window::Window;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
pub(crate) trait Window:
    raw_window_handle::HasWindowHandle + raw_window_handle::HasDisplayHandle
{
}

use crate::{
    DialogFilter, MessageDialogButtons, MessageDialogLevel, MessageDialogRequest,
    OpenDialogRequest, PickDirectoryRequest, SaveDialogRequest,
};

#[cfg(all(any(target_os = "windows", target_os = "macos"), feature = "wgpu"))]
impl Window for std::sync::Arc<dyn plico_wgpu::SurfaceHost> {}

#[derive(Clone)]
pub(crate) enum Dialog {
    Message(MessageDialogRequest),
    Files(FileDialog),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileMode {
    Open { multiple: bool },
    Save,
    Directory,
}

#[cfg(all(target_os = "linux", feature = "wgpu"))]
impl FileMode {
    pub fn default_title(self) -> &'static str {
        match self {
            Self::Open { .. } => "Open File",
            Self::Save => "Save File",
            Self::Directory => "Select Folder",
        }
    }
}

/// Normalize optional fields once, before selecting a platform backend.
#[derive(Clone)]
pub(crate) struct FileDialog {
    pub mode: FileMode,
    pub title: Option<String>,
    pub directory: Option<String>,
    pub default_name: Option<String>,
    pub filters: Vec<DialogFilter>,
}

impl FileDialog {
    pub fn open(r: OpenDialogRequest) -> Self {
        Self::new(
            FileMode::Open {
                multiple: r.multiple,
            },
            r.title,
            r.directory,
            None,
            r.filters,
        )
    }

    pub fn save(r: SaveDialogRequest) -> Self {
        Self::new(
            FileMode::Save,
            r.title,
            r.directory,
            r.default_name,
            r.filters,
        )
    }

    pub fn directory(r: PickDirectoryRequest) -> Self {
        Self::new(FileMode::Directory, r.title, r.directory, None, Vec::new())
    }

    fn new(
        mode: FileMode,
        title: Option<String>,
        directory: Option<String>,
        default_name: Option<String>,
        mut filters: Vec<DialogFilter>,
    ) -> Self {
        filters.retain(|f| !f.name.is_empty() && !f.extensions.is_empty());
        Self {
            mode,
            title: title.filter(|s| !s.is_empty()),
            directory: directory.filter(|s| !s.is_empty()),
            default_name: default_name.filter(|s| !s.is_empty()),
            filters,
        }
    }

    pub fn show(
        self,
        parent: Option<&dyn Window>,
    ) -> impl Future<Output = Option<Vec<String>>> + use<> {
        let mut dialog = AsyncFileDialog::new();
        if let Some(parent) = parent {
            dialog = dialog.set_parent(parent);
        }
        if let Some(title) = self.title {
            dialog = dialog.set_title(title);
        }
        if let Some(directory) = self.directory {
            dialog = dialog.set_directory(Path::new(&directory));
        }
        for filter in self.filters {
            dialog = dialog.add_filter(&filter.name, &filter.extensions);
        }
        if let Some(name) = self.default_name {
            dialog = dialog.set_file_name(name);
        }
        async move {
            let path = match self.mode {
                FileMode::Open { multiple: true } => {
                    return dialog
                        .pick_files()
                        .await
                        .map(|files| files.into_iter().map(file_path).collect());
                }
                FileMode::Open { multiple: false } => dialog.pick_file().await,
                FileMode::Save => dialog.save_file().await,
                FileMode::Directory => dialog.pick_folder().await,
            };
            path.map(|file| vec![file_path(file)])
        }
    }
}

fn file_path(file: rfd::FileHandle) -> String {
    file.path().to_string_lossy().into_owned()
}

pub(crate) fn message_dialog(
    parent: Option<&dyn Window>,
    request: MessageDialogRequest,
) -> impl Future<Output = String> + use<> {
    let mut dialog = AsyncMessageDialog::new()
        .set_description(request.message)
        .set_level(match request.level {
            MessageDialogLevel::Info => MessageLevel::Info,
            MessageDialogLevel::Warning => MessageLevel::Warning,
            MessageDialogLevel::Error => MessageLevel::Error,
        })
        .set_buttons(match request.buttons {
            MessageDialogButtons::Ok => MessageButtons::Ok,
            MessageDialogButtons::OkCancel => MessageButtons::OkCancel,
            MessageDialogButtons::YesNo => MessageButtons::YesNo,
            MessageDialogButtons::YesNoCancel => MessageButtons::YesNoCancel,
        });
    if let Some(parent) = parent {
        dialog = dialog.set_parent(parent);
    }
    if let Some(title) = request.title.filter(|title| !title.is_empty()) {
        dialog = dialog.set_title(title);
    }
    async move {
        match dialog.show().await {
            MessageDialogResult::Yes => "yes",
            MessageDialogResult::No => "no",
            MessageDialogResult::Ok => "ok",
            MessageDialogResult::Cancel => "cancel",
            MessageDialogResult::Custom(_) => "custom",
        }
        .into()
    }
}

#[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
pub(crate) fn show_notification(
    app_name: &str,
    request: NotificationRequest,
) -> Result<(), String> {
    notification_builder(app_name, &request)?
        .show()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
pub(crate) fn notification_builder(
    app_name: &str,
    request: &NotificationRequest,
) -> Result<notify_rust::Notification, String> {
    if request.title.trim().is_empty() {
        return Err("notification title must not be empty".into());
    }
    let mut notification = notify_rust::Notification::new();
    notification.appname(app_name).summary(&request.title);
    if let Some(body) = request.body.as_deref() {
        notification.body(body);
    }
    if let Some(icon) = request.icon.as_deref() {
        #[cfg(target_os = "windows")]
        notification.image_path(icon);
        #[cfg(not(target_os = "windows"))]
        notification.icon(icon);
    }
    #[cfg(target_os = "windows")]
    notification.app_id(app_name);
    #[cfg(all(unix, not(target_os = "macos")))]
    if request.silent {
        notification.hint(notify_rust::Hint::SuppressSound(true));
    }
    Ok(notification)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_configuration_accepts_empty_optional_fields() {
        let _dialog = FileDialog::open(OpenDialogRequest::default()).show(None);
        let request = FileDialog::save(SaveDialogRequest {
            title: Some(String::new()),
            directory: Some(String::new()),
            default_name: Some(String::new()),
            filters: vec![
                DialogFilter {
                    name: "Empty".into(),
                    extensions: vec![],
                },
                DialogFilter {
                    name: String::new(),
                    extensions: vec!["txt".into()],
                },
                DialogFilter {
                    name: "All".into(),
                    extensions: vec!["*".into()],
                },
            ],
        });
        assert_eq!(request.title, None);
        assert_eq!(request.directory, None);
        assert_eq!(request.default_name, None);
        assert_eq!(request.filters.len(), 1);
        assert_eq!(request.filters[0].name, "All");
    }

    #[test]
    #[cfg(any(not(target_os = "linux"), feature = "linux-dbus"))]
    fn empty_notification_titles_are_rejected_without_contacting_the_os() {
        let result = show_notification(
            "Wabou Test",
            NotificationRequest {
                title: "   ".into(),
                body: None,
                icon: None,
                silent: false,
            },
        );
        assert_eq!(result, Err("notification title must not be empty".into()));
    }
}
