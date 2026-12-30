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
#[cfg(not(desktop_target))]
mod platform {
    pub(in crate::desktop) struct Monitor;
    impl Monitor {
        pub(crate) fn start(_: super::Emit) -> Result<Self, String> {
            Err("desktop session events are unsupported on this platform".into())
        }
    }
}

pub(super) use platform::Monitor;

#[cfg(target_os = "linux")]
pub(super) use platform::Status;

#[cfg(not(target_os = "linux"))]
#[derive(Default)]
pub(super) struct Status(std::sync::atomic::AtomicBool);

#[cfg(not(target_os = "linux"))]
impl Status {
    pub(super) fn monitored(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Acquire)
    }

    pub(super) fn idle(&self) -> Option<std::time::Duration> {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        return platform::idle();
        #[cfg(not(desktop_target))]
        None
    }
}

pub(super) fn start(status: Arc<Status>, emit: Emit) -> Result<Monitor, String> {
    #[cfg(target_os = "linux")]
    return Monitor::start(status, emit);
    #[cfg(not(target_os = "linux"))]
    {
        let monitor = Monitor::start(emit)?;
        status.0.store(true, std::sync::atomic::Ordering::Release);
        Ok(monitor)
    }
}
