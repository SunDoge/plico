use std::{sync::Arc, time::Duration};

use plico::ShaderTransition;

#[derive(Clone, Copy, PartialEq)]
struct Tween {
    index: usize,
    from: f32,
    to: f32,
    start: Duration,
    duration: Duration,
}

impl Tween {
    fn active(self, now: Duration) -> bool {
        now.saturating_sub(self.start) < self.duration
    }

    fn sample(self, now: Duration) -> f32 {
        let t =
            (now.saturating_sub(self.start).as_secs_f64() / self.duration.as_secs_f64()).min(1.);
        let eased = t * t * (3. - 2. * t);
        (f64::from(self.from) + (f64::from(self.to) - f64::from(self.from)) * eased) as f32
    }
}

#[derive(Default)]
pub(super) struct UniformMotion(Vec<Tween>);

impl UniformMotion {
    pub(super) fn retarget(
        &mut self,
        now: Duration,
        from: &[f32],
        to: &[f32],
        transitions: &[ShaderTransition],
    ) -> bool {
        if transitions.is_empty() {
            let changed = !self.0.is_empty();
            self.0.clear();
            return changed;
        }
        let next: Vec<_> = transitions
            .iter()
            .filter_map(|transition| {
                let index = transition.index;
                let to = to[index];
                let duration = Duration::from_millis(u64::from(transition.milliseconds));
                if duration.is_zero() {
                    return None;
                }
                let prior = self
                    .0
                    .iter()
                    .find(|motion| motion.index == index && motion.active(now));
                if let Some(prior) = prior
                    && prior.to == to
                    && prior.duration == duration
                {
                    return Some(*prior);
                }
                let from = prior.map_or_else(
                    || from.get(index).copied(),
                    |motion| Some(motion.sample(now)),
                )?;
                (from != to).then_some(Tween {
                    index,
                    from,
                    to,
                    start: now,
                    duration,
                })
            })
            .collect();
        if next == self.0 {
            return false;
        }
        self.0 = next;
        true
    }

    pub(super) fn sample(&self, now: Duration, target: &Arc<[f32]>) -> (Arc<[f32]>, bool) {
        let mut active = self.0.iter().filter(|motion| motion.active(now)).peekable();
        if active.peek().is_none() {
            return (Arc::clone(target), false);
        }
        let mut values = target.to_vec();
        for motion in active {
            values[motion.index] = motion.sample(now);
        }
        (values.into(), true)
    }
}
