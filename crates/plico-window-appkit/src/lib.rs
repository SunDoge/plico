//! Opt-in AppKit driver. No registration in the desktop backend selection.
#[cfg(target_os = "macos")]
mod driver;
#[cfg(any(test, target_os = "macos"))]
mod text;
#[cfg(target_os = "macos")]
pub use driver::{AppKitLoop, run_source};
