//! Native Win32 desktop driver and compositor integration.
#![cfg(target_os = "windows")]

mod backdrop;
pub use backdrop::Backdrop;
#[cfg(feature = "driver")]
mod driver;
#[cfg(feature = "driver")]
pub use driver::{Win32Loop, run_source};
#[cfg(feature = "driver")]
pub use plico_window::{Driver, Host, Key};
