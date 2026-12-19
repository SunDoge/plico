use crate::system::wayland_dialog::portal_runtime;
use futures_util::future::{Either, select};
use plico_window::DialogParent;
use std::{collections::HashMap, time::Duration};
use tokio::sync::oneshot;
use zbus::zvariant::{OwnedObjectPath, Value};

#[cfg(test)]
mod tests;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const INHIBIT: &str = "org.freedesktop.portal.Inhibit";
const REQUEST: &str = "org.freedesktop.portal.Request";
const FLAG_IDLE: u32 = 8;
const TOKEN: &str = "plico_idle";

pub(super) struct PortalInhibit {
    parent: DialogParent,
    presented: bool,
    stop: Option<oneshot::Sender<()>>,
}

impl PortalInhibit {
    pub fn new(parent: DialogParent) -> Self {
        Self {
            parent,
            presented: false,
            stop: None,
        }
    }

    pub fn presented(&mut self) {
        self.presented = true;
    }

    pub fn sync(&mut self, requested: bool) {
        if !requested || !self.presented {
            self.stop = None;
        } else if self.stop.is_none()
            && let Ok(runtime) = portal_runtime()
        {
            let (stop, cancelled) = oneshot::channel();
            self.stop = Some(stop);
            let parent = self.parent.clone();
            runtime.spawn(async move {
                if let Err(error) = hold(parent, cancelled).await {
                    tracing::debug!(%error, "Display idle inhibition unavailable");
                }
            });
        }
    }
}

async fn hold(parent: DialogParent, stop: oneshot::Receiver<()>) -> zbus::Result<()> {
    let cancelled = Box::pin(async {
        let _ = select(stop, Box::pin(parent.closed())).await;
    });
    let open = Box::pin(async {
        let window = if let Some(xid) = parent.xid() {
            format!("x11:{xid:x}")
        } else {
            parent
                .handle()
                .await
                .map(|handle| format!("wayland:{handle}"))
                .unwrap_or_default()
        };
        let connection = zbus::Connection::session().await?;
        Ok::<_, zbus::Error>((window, connection))
    });
    let Either::Left((opened, cancelled)) = select(open, cancelled).await else {
        return Ok(());
    };
    let (window, connection) = opened?;
    let result = inhibit(&connection, window, cancelled).await;
    // Even before the portal returns a request handle, dropping our dedicated
    // bus connection lets the portal withdraw the sender's inhibition.
    let _ = connection.close().await;
    result
}

async fn inhibit(
    connection: &zbus::Connection,
    window: String,
    cancelled: std::pin::Pin<Box<impl std::future::Future<Output = ()>>>,
) -> zbus::Result<()> {
    let options = HashMap::from([
        ("handle_token", Value::from(TOKEN)),
        ("reason", Value::from("Keep the display awake")),
    ]);
    let body = (window, FLAG_IDLE, options);
    // Inhibit returns a handle immediately. Successful portals need not send
    // Request.Response. Close the handle even when no signal arrived.
    let call = connection.call_method(Some(PORTAL), PATH, Some(INHIBIT), "Inhibit", &body);
    let path = match select(Box::pin(call), cancelled).await {
        Either::Left((reply, cancelled)) => {
            let request: OwnedObjectPath = reply?.body().deserialize()?;
            cancelled.await;
            request.to_string()
        }
        Either::Right(_) => {
            let Some(sender) = connection.unique_name() else {
                return Ok(());
            };
            request_path(sender.as_str())
        }
    };
    let _ = tokio::time::timeout(
        Duration::from_secs(2),
        connection.call_method(Some(PORTAL), path.as_str(), Some(REQUEST), "Close", &()),
    )
    .await;
    Ok(())
}

fn request_path(sender: &str) -> String {
    let sender = sender.trim_start_matches(':').replace('.', "_");
    format!("{PATH}/request/{sender}/{TOKEN}")
}
