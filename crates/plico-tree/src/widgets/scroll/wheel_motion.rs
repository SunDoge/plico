//! Discrete wheel retargeting follows MyGO ui/wheel.go at
//! acf2fdd3e4a7d954f63fe11729a4799fc853b939 (MIT, licenses/MyGo-MIT.txt).
//! Keep Plico's 160 ms cubic ease-out used by the immediate runtime.

use std::time::Duration;

use plico::{Animation, Easing, ValueChannel};

use super::ScrollWidget;
use crate::widget::EventResult;

const WHEEL: Animation = Animation::tween(Duration::from_millis(160), Easing::EaseOut);

#[derive(Default)]
pub(super) struct WheelMotion {
    axes: [Option<Glide>; 2],
}

struct Glide {
    position: ValueChannel,
    target: f32,
}

impl ScrollWidget {
    pub(crate) fn wheel_motion_pending(&self) -> bool {
        self.wheel_motion.is_some()
    }

    pub(crate) fn wheel_snap_deadline(&self) -> Option<Duration> {
        self.snap.as_ref()?;
        self.snap_at
    }

    pub(crate) fn scroll_motion_scheduled(&self) -> bool {
        self.wheel_motion_pending() || self.wheel_snap_deadline().is_some()
    }

    pub(super) fn primary_wheel_target(&self) -> Option<f32> {
        self.wheel_motion.as_ref()?.axes[0]
            .as_ref()
            .map(|glide| glide.target)
    }

    pub(super) fn queue_primary_wheel_target(&mut self, target: f32, now: Duration) {
        self.queue_wheel_target(0, self.primary.offset, target, now);
    }

    fn queue_wheel_target(&mut self, axis: usize, position: f32, target: f32, now: Duration) {
        let motion = self.wheel_motion.get_or_insert_with(Box::default);
        let glide = motion.axes[axis].get_or_insert_with(|| Glide {
            position: ValueChannel::new(position, now),
            target: position,
        });
        glide.target = target;
        glide.position.sample(now, target, WHEEL, false);
    }

    pub(super) fn queue_wheel(&mut self, deltas: [f32; 2], now: Duration) -> [f32; 2] {
        let axes = [self.axis, self.axis.other()];
        std::array::from_fn(|index| {
            let delta = deltas[index];
            let Some(scroll) = self.position(axes[index]) else {
                return 0.;
            };
            if !delta.is_finite() || delta == 0. {
                return 0.;
            }
            let pending = self
                .wheel_motion
                .as_ref()
                .and_then(|motion| motion.axes[index].as_ref())
                .map_or(scroll.offset, |glide| glide.target);
            let base = if (pending - scroll.offset) * delta < 0. {
                scroll.offset
            } else {
                pending
            };
            let target = (base + delta).clamp(0., scroll.range());
            let consumed = target - base;
            if consumed.abs() <= Self::OFFSET_EPSILON {
                return 0.;
            }

            self.queue_wheel_target(index, scroll.offset, target, now);
            consumed
        })
    }

    pub(crate) fn sample_wheel_motion(&mut self, now: Duration, reduced: bool) -> EventResult {
        let Some(mut motion) = self.wheel_motion.take() else {
            return self.settle_snap(now, reduced);
        };
        let offset = [self.primary.offset, self.secondary_offset()];
        let sampled = std::array::from_fn(|axis| {
            let Some(glide) = &mut motion.axes[axis] else {
                return offset[axis];
            };
            let (offset, moving) = glide.position.sample(now, glide.target, WHEEL, reduced);
            if !moving {
                motion.axes[axis] = None;
            }
            offset
        });
        if motion.axes.iter().any(Option::is_some) {
            self.wheel_motion = Some(motion);
        }
        let [along, cross] = sampled;
        self.scroll_axes_with_tolerance(along, cross, 0.)
    }

    pub(super) fn constrain_wheel_motion(&mut self) {
        let ranges = [
            self.max_scroll(),
            self.secondary.map_or(0., |axis| axis.range()),
        ];
        if let Some(motion) = &mut self.wheel_motion {
            for (glide, range) in motion.axes.iter_mut().zip(ranges) {
                if glide.as_ref().is_some_and(|glide| glide.target > range) {
                    *glide = None;
                }
            }
            if motion.axes.iter().all(Option::is_none) {
                self.wheel_motion = None;
            }
        }
    }
}
