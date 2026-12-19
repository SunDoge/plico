//! AppKit event loop and native window driver for Plico.
#[cfg(target_os = "macos")]
mod driver;
#[cfg(any(test, target_os = "macos"))]
mod frame_pacing;
#[cfg(target_os = "macos")]
mod macos_frame_clock;
#[cfg(any(test, target_os = "macos"))]
mod text;
#[cfg(target_os = "macos")]
pub use driver::{AppKitLoop, run_source};
