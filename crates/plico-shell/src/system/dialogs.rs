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
