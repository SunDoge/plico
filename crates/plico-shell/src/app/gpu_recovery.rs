//! Bound GPU recreation after a failed replacement, following MyGO 7c453ff0.

use super::{App, FrameWake};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) enum GpuRecovery {
    #[default]
    Idle,
    Waiting {
        deadline: Instant,
        delay: Duration,
        redraw_queued: bool,
    },
    Restored {
        at: Instant,
        delay: Duration,
    },
}

impl GpuRecovery {
    const MIN_DELAY: Duration = Duration::from_secs(1);
    const MAX_DELAY: Duration = Duration::from_secs(30);
    const STABLE_INTERVAL: Duration = Duration::from_secs(60);

    pub(super) fn waiting(&self) -> bool {
        matches!(self, Self::Waiting { .. })
    }

    fn can_attempt(&self, now: Instant) -> bool {
        !matches!(self, Self::Waiting { deadline, .. } if now < *deadline)
    }

    pub(super) fn wake(&mut self, now: Instant, visible: bool) -> FrameWake {
        match self {
            Self::Waiting { redraw_queued, .. } if !visible => {
                *redraw_queued = false;
                FrameWake::Idle
            }
            Self::Waiting { deadline, .. } if now < *deadline => FrameWake::Deadline(*deadline),
            Self::Waiting { redraw_queued, .. } => {
                if std::mem::replace(redraw_queued, true) {
                    FrameWake::Idle
                } else {
                    FrameWake::Redraw
                }
            }
            // A newly reported loss is also signaled through the surface wake.
            _ => FrameWake::Idle,
        }
    }

    fn previous_delay(&self, now: Instant) -> Duration {
        match self {
            Self::Waiting { delay, .. } => *delay,
            Self::Restored { at, delay }
                if now.saturating_duration_since(*at) < Self::STABLE_INTERVAL =>
            {
                *delay
            }
            _ => Duration::ZERO,
        }
    }

    pub(super) fn failed(&mut self, now: Instant) {
        let delay = (self.previous_delay(now) * 2).clamp(Self::MIN_DELAY, Self::MAX_DELAY);
        *self = Self::Waiting {
            deadline: now + delay,
            delay,
            redraw_queued: false,
        };
    }

    fn restored(&mut self, now: Instant) {
        *self = Self::Restored {
            at: now,
            delay: self.previous_delay(now),
        };
    }
}

impl App {
    pub(super) fn recover_gpu(&mut self, now: Instant) -> bool {
        let Some(shell) = self.state.as_mut() else {
            return false;
        };
        if !shell.renderer.device_lost() {
            return true;
        }
        if !self.gpu_recovery.can_attempt(now) {
            return false;
        }

        match shell.renderer.recover_device() {
            Ok(true) => {
                self.source.set_gpu_context(shell.gpu_context());
                shell.scene = plico_renderer::Scene::new();
                self.present_retry_pending = false;
                self.scheduled_frame_deadline = None;
                self.skipped_present_deadline = None;
                #[cfg(target_os = "linux")]
                self.wayland_clock.reset();
                self.gpu_recovery.restored(Instant::now());
                true
            }
            Ok(false) => true,
            Err(error) => {
                crate::telemetry::report_error("GPU recovery failed", &error);
                if shell.initial_show_pending() {
                    self.fail_initial_frame(error);
                } else {
                    if !self.gpu_recovery.waiting() {
                        self.source.set_gpu_context(None);
                    }
                    // Start the wait after the failed acquisition returns.
                    self.gpu_recovery.failed(Instant::now());
                }
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_back_off_and_wake_a_visible_window_once_per_deadline() {
        let start = Instant::now();
        let mut retry = GpuRecovery::default();
        assert!(retry.can_attempt(start));
        let mut failed_at = start;
        for delay in [1, 2, 4, 8, 16, 30, 30] {
            retry.failed(failed_at);
            let deadline = failed_at + Duration::from_secs(delay);
            assert!(!retry.can_attempt(deadline - Duration::from_millis(1)));
            assert_eq!(retry.wake(failed_at, true), FrameWake::Deadline(deadline));
            assert_eq!(retry.wake(deadline, false), FrameWake::Idle);
            assert!(retry.can_attempt(deadline));
            assert_eq!(retry.wake(deadline, true), FrameWake::Redraw);
            assert_eq!(retry.wake(deadline, true), FrameWake::Idle);
            failed_at = deadline;
        }
    }

    #[test]
    fn briefly_restored_devices_keep_the_backoff_until_stable() {
        let start = Instant::now();
        let mut retry = GpuRecovery::default();
        retry.failed(start);
        retry.restored(start + Duration::from_secs(1));
        retry.failed(start + Duration::from_secs(2));
        assert_eq!(
            retry.wake(start + Duration::from_secs(2), true),
            FrameWake::Deadline(start + Duration::from_secs(4)),
        );
        retry.restored(start + Duration::from_secs(4));
        let stable = start + Duration::from_secs(64);
        retry.failed(stable);
        assert_eq!(
            retry.wake(stable, true),
            FrameWake::Deadline(stable + Duration::from_secs(1)),
        );
    }
}
