#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

#[cfg(feature = "archives")]
mod archive;
mod download;
mod feed;
#[cfg(feature = "https")]
mod https;
mod install;
mod storage;

pub use download::{Download, Progress};
pub use feed::{SIGNATURE_CONTEXT, Source, Update, Updater};
#[cfg(feature = "https")]
pub use https::Https;
pub use install::{FirstLaunch, Installation, Installed, Staged};
pub use semver::Version;

use snafu::Snafu;
use std::io;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Snafu)]
#[non_exhaustive]
pub enum Error {
    #[snafu(display("Invalid updater configuration: {reason}"))]
    Config { reason: &'static str },
    #[snafu(display("Invalid update manifest: {reason}"))]
    Manifest { reason: &'static str },
    #[snafu(display("Update manifest signature is invalid"))]
    Signature,
    #[snafu(display("Update data failed integrity verification: {reason}"))]
    Integrity { reason: &'static str },
    #[snafu(display("Unsupported update archive: {reason}"))]
    Archive { reason: &'static str },
    #[snafu(display("Update cancelled"))]
    Cancelled,
    #[snafu(display("Another update is in progress"))]
    Busy,
    #[snafu(display("The installed update must be confirmed or rolled back first"))]
    Pending,
    #[snafu(display(
        "Startup of {failed} was not confirmed. Restored {restored}. Exit and reopen the app."
    ))]
    RolledBack { failed: Version, restored: Version },
    #[snafu(display("The installation or its backup changed unexpectedly"))]
    Changed,
    #[snafu(display("Application declined installation: {source}"))]
    BeforeInstall { source: io::Error },
    #[snafu(display("Could not restart the update. Previous version restored: {source}"))]
    Restart { source: io::Error },
    #[snafu(display("Cannot read release asset {name}: {source}"))]
    Fetch { name: String, source: io::Error },
    #[snafu(context(false), display("Invalid update metadata: {source}"))]
    Metadata { source: serde_json::Error },
    #[snafu(context(false), display("Update I/O failed: {source}"))]
    Io { source: io::Error },
}
