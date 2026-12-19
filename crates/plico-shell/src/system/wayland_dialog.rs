use super::*;
use crate::{EffectErrorCode, EffectResult};
use ashpd::{
    WindowIdentifier,
    desktop::{
        Request, ResponseError,
        file_chooser::{FileFilter, SelectedFiles},
    },
};
use futures_util::future::{Either, select};

impl FileDialog {
    /// Only an unavailable portal permits trying another chooser.
    pub(crate) async fn try_portal(
        &self,
        parent: &plico_window::DialogParent,
    ) -> Option<EffectResult> {
        let identifier = if let Some(xid) = parent.xid() {
            Some(WindowIdentifier::from_xid(xid.into()))
        } else {
            parent
                .handle()
                .await
                .map(WindowIdentifier::from_xdg_foreign_exported)
        };
        if parent.is_closed() {
            return Some(EffectResult::DialogPaths(None));
        }
        let runtime = match portal_runtime() {
            Ok(runtime) => runtime,
            Err(error) => return Some(failed(error)),
        };
        let mut task = PortalTask(runtime.spawn(self.clone().choose(identifier)));
        match select(&mut task.0, std::pin::pin!(parent.closed())).await {
            Either::Left((Ok(result), _)) => result,
            Either::Left((Err(error), _)) => Some(failed(error)),
            Either::Right(_) => Some(EffectResult::DialogPaths(None)),
        }
    }

    // None denotes an unavailable portal. A dismissed chooser is a completed
    // request and must never open a second dialog.
    async fn choose(self, parent: Option<WindowIdentifier>) -> Option<EffectResult> {
        // This request owns its bus connection. Dropping the task on window
        // close also withdraws the sender from the desktop portal.
        let connection = match zbus::Connection::session().await {
            Ok(connection) => connection,
            Err(error @ (zbus::Error::Connection(..) | zbus::Error::InputOutput(_))) => {
                tracing::debug!(%error, "could not connect to the FileChooser portal");
                return None;
            }
            Err(error) => return Some(failed(error)),
        };
        Some(
            match self
                .request(parent, connection)
                .await
                .and_then(|request| request.response())
            {
                Ok(result) => EffectResult::DialogPaths(Some(
                    result
                        .uris()
                        .iter()
                        .filter_map(|uri| {
                            let url = url::Url::parse(uri.as_str()).ok()?;
                            url.to_file_path()
                                .ok()
                                .map(|p| p.to_string_lossy().into_owned())
                        })
                        .collect(),
                )),
                Err(
                    ashpd::Error::Response(ResponseError::Cancelled)
                    | ashpd::Error::Portal(
                        ashpd::PortalError::Cancelled(_) | ashpd::PortalError::WindowDestroyed(_),
                    ),
                ) => EffectResult::DialogPaths(None),
                Err(error) if unavailable(&error) => {
                    tracing::debug!(%error, "FileChooser portal is unavailable");
                    return None;
                }
                Err(error) => failed(error),
            },
        )
    }

    async fn request(
        &self,
        parent: Option<WindowIdentifier>,
        connection: zbus::Connection,
    ) -> ashpd::Result<Request<SelectedFiles>> {
        let title = self.title.as_deref();
        if self.mode == FileMode::Save {
            let mut dialog = SelectedFiles::save_file()
                .connection(Some(connection))
                .identifier(parent)
                .modal(true)
                .title(title)
                .current_name(self.default_name.as_deref())
                .filters(filters(&self.filters));
            if let Some(dir) = self.directory.as_deref() {
                dialog = dialog.current_folder(dir)?;
            }
            return dialog.send().await;
        }
        let dialog = SelectedFiles::open_file()
            .connection(Some(connection))
            .identifier(parent)
            .modal(true)
            .title(title);
        let mut dialog = if let FileMode::Open { multiple } = self.mode {
            dialog.multiple(multiple).filters(filters(&self.filters))
        } else {
            dialog.directory(true)
        };
        if let Some(dir) = self.directory.as_deref() {
            dialog = dialog.current_folder(dir)?;
        }
        dialog.send().await
    }
}

fn unavailable(error: &ashpd::Error) -> bool {
    use zbus::DBusError;
    let name = match error {
        ashpd::Error::PortalNotFound(_) => return true,
        ashpd::Error::Zbus(error) | ashpd::Error::Portal(ashpd::PortalError::ZBus(error)) => {
            match error {
                zbus::Error::MethodError(name, ..) => name.as_str().to_owned(),
                zbus::Error::FDO(error) => error.name().as_str().to_owned(),
                _ => return false,
            }
        }
        _ => return false,
    };
    matches!(
        name.as_str(),
        "org.freedesktop.DBus.Error.ServiceUnknown"
            | "org.freedesktop.DBus.Error.NameHasNoOwner"
            | "org.freedesktop.DBus.Error.UnknownMethod"
            | "org.freedesktop.DBus.Error.UnknownInterface"
            | "org.freedesktop.DBus.Error.UnknownObject"
    )
}

fn filters(options: &[DialogFilter]) -> impl Iterator<Item = FileFilter> {
    options.iter().map(|filter| {
        filter
            .extensions
            .iter()
            .fold(FileFilter::new(&filter.name), |item, extension| {
                if extension.is_empty() || extension == "*" {
                    item.glob("*")
                } else {
                    item.glob(&format!("*.{extension}"))
                }
            })
    })
}

pub(crate) fn failed(error: impl std::fmt::Display) -> EffectResult {
    EffectResult::Error {
        code: EffectErrorCode::PlatformFailure,
        message: error.to_string(),
    }
}

pub(crate) fn portal_runtime() -> Result<&'static tokio::runtime::Runtime, &'static std::io::Error>
{
    use std::sync::OnceLock;
    static RUNTIME: OnceLock<std::io::Result<tokio::runtime::Runtime>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .thread_name("plico-desktop-portal")
                .enable_all()
                .build()
        })
        .as_ref()
}

struct PortalTask(tokio::task::JoinHandle<Option<EffectResult>>);
impl Drop for PortalTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}
