use super::WatchError;
use std::time::Duration;

/// Detection strategy chosen by the native caller after granting a watch root.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WatchMode {
    /// Precise changes from the native notification service.
    #[default]
    Native,
    /// Directory-level native hints, without a snapshot of files.
    HintsOnly,
    /// Use precise polling only when the native service is unsupported.
    NativeOrPoll(Duration),
    /// Always compare snapshots at this interval. Zero selects one second.
    Poll(Duration),
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Backend<T> {
    Native(T),
    Poll(Duration),
}

pub(super) fn backend<T>(
    mode: WatchMode,
    open: impl FnOnce() -> Result<T, WatchError>,
) -> Result<Backend<T>, WatchError> {
    match mode {
        WatchMode::Poll(interval) => Ok(Backend::Poll(if interval.is_zero() {
            Duration::from_secs(1)
        } else {
            interval
        })),
        WatchMode::NativeOrPoll(interval) => match open() {
            Err(WatchError::Unsupported) if !interval.is_zero() => Ok(Backend::Poll(interval)),
            other => other.map(Backend::Native),
        },
        _ => open().map(Backend::Native),
    }
}
