//! Per-window admission policy. Native pumps own the event queues and clock
//! sources; this policy never sleeps or reads a clock itself.
use super::{Duration, FrameRetry, FrameSource, Instant, WindowFrame};

#[derive(Default)]
pub struct WindowScheduler {
    pub(super) retry: FrameRetry,
    next_sample: Option<Instant>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameGate {
    /// Animation is admitted by the timer or GPU backpressure.
    #[default]
    Open,
    /// A display callback paces continuous animation, not explicit damage.
    AwaitDisplay,
    /// This tick is a display callback. Ignore the timer estimate.
    DisplayTick,
    /// A compositor frame callback or configure is outstanding.
    AwaitSurface,
    /// Do not submit. Input, host work and maintenance remain independent.
    Hidden,
}

#[derive(Clone, Copy)]
pub struct FrameDemand {
    pub dirty: bool,
    pub continuous: bool,
    pub deadline: Option<Instant>,
    pub gate: FrameGate,
}

impl FrameDemand {
    pub fn new(source: &dyn FrameSource, dirty: bool, gate: FrameGate) -> Self {
        Self {
            dirty,
            continuous: source.has_anim(),
            deadline: source.animation_deadline(),
            gate,
        }
    }
}

impl WindowScheduler {
    pub fn delay(&self, now: Instant, demand: FrameDemand) -> Option<Duration> {
        use FrameGate::*;
        if matches!(demand.gate, Hidden | AwaitSurface) {
            return None;
        }
        let retry = self.retry.delay(now)?;
        if demand.dirty {
            return Some(retry);
        }
        let animation = match (demand.continuous, demand.gate) {
            (true, Open) => Some(self.next_sample.unwrap_or(now)),
            (true, DisplayTick) => Some(now),
            _ => None,
        };
        animation
            .into_iter()
            .chain(demand.deadline)
            .min()
            .map(|at| at.saturating_duration_since(now).max(retry))
    }
    pub(super) fn presented(
        &mut self,
        now: Instant,
        accepted: bool,
        pending: bool,
        skipped: bool,
        rate: Option<u32>,
    ) {
        let mhz = rate.filter(|&v| v > 0).unwrap_or(60_000);
        let interval = Duration::from_secs_f64(1000. / f64::from(mhz));
        self.retry = FrameRetry::after_present(accepted, pending, now, interval);
        self.next_sample = (accepted && skipped).then(|| now + interval);
    }
}

impl WindowFrame {
    pub fn timeout(&self, demand: FrameDemand) -> Option<Duration> {
        self.scheduler
            .delay(Instant::now(), demand)
            .into_iter()
            .chain(self.maintenance())
            .min()
    }
    pub fn ready(&self, demand: FrameDemand) -> bool {
        self.scheduler.delay(Instant::now(), demand) == Some(Duration::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FrameGate::*;
    #[test]
    fn hidden_and_compositor_wait_park_even_overdue_frames() {
        let now = Instant::now();
        let s = WindowScheduler::default();
        let mut d = FrameDemand {
            dirty: true,
            continuous: true,
            deadline: Some(now),
            gate: Hidden,
        };
        for gate in [Hidden, AwaitSurface] {
            d.gate = gate;
            assert_eq!(s.delay(now, d), None);
        }
        d.gate = AwaitDisplay;
        assert_eq!(s.delay(now, d), Some(Duration::ZERO));
        d.dirty = false;
        d.deadline = None;
        assert_eq!(s.delay(now, d), None);
        d.gate = DisplayTick;
        assert_eq!(s.delay(now, d), Some(Duration::ZERO));
    }
    #[test]
    fn skipped_frames_follow_monitor_and_gpu_wait_dominates() {
        let now = Instant::now();
        let mut s = WindowScheduler::default();
        let mut d = FrameDemand {
            dirty: false,
            continuous: true,
            deadline: None,
            gate: Open,
        };
        for hz in [60, 120, 144, 240] {
            s.presented(now, true, false, true, Some(hz * 1000));
            let interval = Duration::from_secs_f64(1. / f64::from(hz));
            assert_eq!(s.delay(now, d), Some(interval));
            assert_eq!(s.delay(now + interval, d), Some(Duration::ZERO));
        }
        d.deadline = Some(now);
        assert_eq!(s.delay(now, d), Some(Duration::ZERO));
        s.presented(now, false, true, false, None);
        d.dirty = true;
        assert_eq!(s.delay(now, d), None);
        s.presented(now, false, false, false, Some(120000));
        assert_eq!(s.delay(now, d), Some(Duration::from_secs_f64(1. / 120.)));
    }
}
