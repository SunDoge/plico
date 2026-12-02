//! Native system privacy checks and settings guides.
//!
//! Following MyGO plugins/permissionflow at 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc.
//! Run blocking waits on a host worker. Call [`Cancellation::cancel`] when
//! the owning window closes or the user cancels the guide.

#[cfg(target_os = "android")]
pub mod android;
mod copy;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(any(test, target_os = "ios"))]
mod ios_status;
#[cfg(target_os = "ios")]
use ios as platform;
#[cfg(any(target_os = "macos", test))]
mod geometry;
mod permission;
mod wait;
#[cfg(any(windows, test))]
mod windows;
pub use permission::Permission;
use snafu::Snafu;

#[derive(Debug, Clone, Default)]
pub struct GuideOptions {
    /// App bundle to drag. Defaults to the running app or its executable.
    pub app: Option<std::path::PathBuf>,
    /// Display name; otherwise the app filename without its extension.
    pub name: Option<String>,
    /// BCP 47 language of the app. The native guide otherwise uses the system language.
    pub locale: Option<String>,
}
pub use wait::Cancellation;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Status {
    Unknown,
    NotDetermined,
    Denied,
    Granted,
}

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("the system does not provide this permission"))]
    Unsupported,
    #[snafu(display(
        "AndroidManifest.xml does not declare all system permissions for {permission}"
    ))]
    MissingDeclaration { permission: Permission },
    #[snafu(display("permission Activity is unavailable"))]
    ActivityUnavailable,
    #[snafu(display("system permission request failed"))]
    System,
    #[snafu(display("Info.plist lacks the permission description {key}"))]
    UsageDescription { key: &'static str },
    #[snafu(display("permission wait cancelled while {status:?}"))]
    Cancelled { status: Status },
    #[snafu(display("permission wait timed out while {status:?}"))]
    TimedOut { status: Status },
    #[snafu(display("could not open the system permission settings (code {code})"))]
    Settings { code: isize },
}

/// Query the current status without presenting a prompt.
pub fn check(permission: Permission) -> Result<Status, Error> {
    platform::check(permission)
}

/// True when granted or when this desktop system does not gate the operation.
pub fn allowed(permission: Permission) -> bool {
    let status = check(permission);
    let ungated_desktop = cfg!(any(
        windows,
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    ));
    matches!(status, Ok(Status::Granted))
        || (ungated_desktop && matches!(status, Err(Error::Unsupported)))
}

/// Ask through the native prompt when available; Windows reports its consent switches.
pub fn request(permission: Permission) -> Result<Status, Error> {
    request_with_cancel(permission, &Cancellation::default())
}

/// Request access on a host worker, interrupting the wait when its owner closes.
pub fn request_with_cancel(permission: Permission, cancel: &Cancellation) -> Result<Status, Error> {
    platform::request(permission, cancel)
}

/// Open the system privacy settings for one permission.
pub fn open_settings(permission: Permission) -> Result<(), Error> {
    platform::open_settings(permission)
}

/// Check immediately and then every 250 ms until granted, unknown or cancelled.
pub fn wait(permission: Permission, cancel: &Cancellation) -> Result<Status, Error> {
    wait::until(
        cancel,
        || check(permission),
        std::time::Duration::from_millis(250),
    )
}

/// Open the settings page and wait for the user to change its switch.
pub fn guide(permission: Permission, cancel: &Cancellation) -> Result<Status, Error> {
    guide_with(permission, cancel, &GuideOptions::default())
}

/// Open a guide with an explicit app bundle or display name.
pub fn guide_with(
    permission: Permission,
    cancel: &Cancellation,
    options: &GuideOptions,
) -> Result<Status, Error> {
    #[cfg(target_os = "macos")]
    {
        macos::guide::run(permission, cancel, options)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = options;
        open_settings(permission)?;
        wait(permission, cancel)
    }
}

#[cfg(windows)]
use windows::native as platform;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "android")]
use android as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(any(windows, target_os = "macos", target_os = "android", target_os = "ios")))]
mod platform {
    use super::*;
    pub(super) fn check(_: Permission) -> Result<Status, Error> {
        Err(Error::Unsupported)
    }
    pub(super) fn request(p: Permission, _: &Cancellation) -> Result<Status, Error> {
        check(p)
    }
    pub(super) fn open_settings(_: Permission) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
}

#[cfg(feature = "ui")]
pub mod ui;

impl Status {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::NotDetermined => "not determined",
            Self::Denied => "denied",
            Self::Granted => "granted",
        }
    }
}
