//! Optional desktop hotkey and capture services.
#![warn(missing_docs)]

#[cfg(all(
    feature = "global-hotkeys",
    any(target_os = "linux", target_os = "windows", target_os = "macos")
))]
pub mod hotkeys;

/// Optional, user-authorized system screenshot capture.
#[cfg(feature = "screen-capture")]
pub mod capture;
