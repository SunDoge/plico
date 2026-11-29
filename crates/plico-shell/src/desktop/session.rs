//! Native notifications adapted from MyGO's platform power observers.
//! See third_party/README.md for source attribution.
use super::SessionEvent;
use std::sync::Arc;

type Emit = Arc<dyn Fn(SessionEvent) + Send + Sync>;

#[cfg(target_os = "linux")]
#[path = "session/linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "session/macos.rs"]
mod platform;
#[cfg(target_os = "windows")]
#[path = "session/windows.rs"]
mod platform;
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform {
    pub(in crate::desktop) struct Monitor;
    impl Monitor {
        pub(crate) fn start(_: super::Emit) -> Result<Self, String> {
            Err("desktop session events are unsupported on this platform".into())
        }
    }
}

pub(super) use platform::Monitor;
