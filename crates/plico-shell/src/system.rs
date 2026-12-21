#[cfg(feature = "dialogs")]
mod dialogs;
#[cfg(feature = "dialogs")]
pub(crate) use dialogs::*;

#[cfg(all(target_os = "linux", feature = "wgpu", feature = "linux-dbus"))]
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

#[cfg(all(
    target_os = "linux",
    feature = "wgpu",
    feature = "linux-dbus",
    feature = "dialogs"
))]
pub(crate) mod wayland_dialog;

#[cfg(all(target_os = "linux", feature = "wgpu"))]
#[cfg(feature = "dialogs")]
pub(crate) fn failed(error: impl std::fmt::Display) -> crate::EffectResult {
    crate::EffectResult::Error {
        code: crate::EffectErrorCode::PlatformFailure,
        message: error.to_string(),
    }
}

#[cfg(feature = "notifications")]
use crate::NotificationRequest;

#[cfg(all(feature = "notifications", target_os = "macos"))]
mod macos;
#[cfg(all(feature = "desktop-integration", target_os = "macos"))]
pub(crate) use macos::observe_notification;
#[cfg(all(feature = "notifications", target_os = "macos"))]
pub(crate) use macos::show_notification;

#[cfg(all(feature = "notifications", not(target_os = "macos")))]
pub(crate) fn show_notification(
    app_name: &str,
    request: NotificationRequest,
) -> Result<(), String> {
    notification_builder(app_name, &request)?
        .show()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(all(feature = "notifications", not(target_os = "macos")))]
fn notification_builder(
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

#[cfg(all(feature = "desktop-integration", not(target_os = "macos")))]
pub(crate) fn observe_notification(
    title: &str,
    _identity: &str,
    request: &NotificationRequest,
) -> Result<bool, String> {
    use notify_rust::NotificationResponse;
    let mut notice = notification_builder(title, request)?;
    notice.timeout(30_000);
    #[cfg(target_os = "windows")]
    notice.app_id(_identity);
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    notice.action("default", title);
    let mut activated = false;
    notice
        .show()
        .and_then(|handle| {
            handle.wait_for_response(|response: &NotificationResponse| {
        activated = matches!(response, NotificationResponse::Default)
            || matches!(response, NotificationResponse::Action(action) if action == "default");
    })
        })
        .map_err(|error| error.to_string())?;
    Ok(activated)
}

#[cfg(all(test, any(feature = "dialogs", feature = "notifications")))]
mod tests {
    use super::*;

    #[test]
    #[cfg(feature = "dialogs")]
    fn dialog_configuration_accepts_empty_optional_fields() {
        use crate::{DialogFilter, OpenDialogRequest, SaveDialogRequest};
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
    #[cfg(feature = "notifications")]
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
