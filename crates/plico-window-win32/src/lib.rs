//! Native Win32 integration. The DWM helper also serves the Winit shell
//! without requiring the standalone wgpu driver.
#![cfg(target_os = "windows")]

mod backdrop;
pub use backdrop::Backdrop;
#[cfg(feature = "driver")]
mod driver;
#[cfg(feature = "driver")]
pub use driver::{Win32Loop, run_source};
#[cfg(feature = "driver")]
pub use plico_window::{Driver, Host, Key};
