//! One-axis draggable motion shared by the MyGO mobile ports.
//! MyGO ui/{draggable,input,motion}.go (MIT, 2b2ff53d).
use crate::{SpringOptions, UiContext};
use std::time::Duration;

#[derive(Clone, Copy)]
pub(super) enum DragAxis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy)]
pub(super) enum DragBounds {
    /// Stop at the bounds while dragged and while the release spring settles.
    Rigid,
    /// Rubber-band relative to the container's dimension.
    Elastic(f32),
}

impl DragAxis {
    fn component(self, [x, y]: [f32; 2]) -> f32 {
        match self {
            Self::Horizontal => x,
            Self::Vertical => y,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Sample {
    at: Duration,
    point: [f32; 2],
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Press {
    origin: Sample,
    offset: f32,
    caught: bool,
    samples: [Sample; 8],
    len: usize,
    dragged: bool,
}

impl Press {
    fn sample(&mut self, at: Duration, point: [f32; 2]) {
        if self.len > 0 && point == self.samples[0].point {
            return;
        }
        self.samples.rotate_right(1);
        self.samples[0] = Sample { at, point };
        self.len = (self.len + 1).min(self.samples.len());
        let [dx, dy] = [
            point[0] - self.origin.point[0],
            point[1] - self.origin.point[1],
        ];
        self.dragged |= dx.hypot(dy) >= 4.;
    }

    fn velocity(&self, now: Duration, axis: DragAxis) -> f32 {
        let newest = self.samples[0];
        if now.saturating_sub(newest.at) > Duration::from_millis(50) {
            return 0.;
        }
        let oldest = self.samples[..self.len]
            .iter()
            .take_while(|s| newest.at.saturating_sub(s.at) <= Duration::from_millis(100))
            .last()
            .copied()
            .unwrap_or(newest);
        let dt = newest.at.saturating_sub(oldest.at).as_secs_f32();
        if dt == 0. {
            return 0.;
        }
        let v = [
            (newest.point[0] - oldest.point[0]) / dt,
            (newest.point[1] - oldest.point[1]) / dt,
        ];
        axis.component(v) * (8000. / v[0].hypot(v[1])).min(1.)
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct DragMotion {
    shown: f32,
    press: Option<Press>,
    initialized: bool,
    moving: bool,
}

impl DragMotion {
    pub(super) fn reset(&mut self, target: f32) {
        *self = Self {
            shown: target,
            ..Self::default()
        };
    }

    pub(super) fn at_rest(&self) -> bool {
        self.press.is_none() && !self.moving
    }

    pub(super) fn update(
        &mut self,
        cx: &mut UiContext,
        axis: DragAxis,
        target: &mut f32,
        [lo, hi]: [f32; 2],
        bounds: DragBounds,
        snap: impl FnOnce(f32) -> f32,
    ) -> f32 {
        const KEY: &str = "drag offset";
        let now = cx.now();
        if !self.initialized {
            self.shown = cx.jump(KEY, target.clamp(lo, hi));
            self.initialized = true;
        }
        let down = cx.pressed();
        let released = cx.take_pointer_release();
        let point = cx.pointer_position().map(|(x, y)| [x as f32, y as f32]);
        if down
            && self.press.is_none()
            && let Some(point) = point
        {
            let (point, at) = cx.take_drag_handoff().unwrap_or((point, now));
            let mut press = Press {
                origin: Sample { at, point },
                offset: self.shown,
                caught: self.moving,
                ..Default::default()
            };
            press.sample(at, point);
            self.press = Some(press);
        }
        let mut velocity = 0.;
        if let Some(press) = &mut self.press {
            if let Some(point) = point {
                press.sample(now, point);
                if press.dragged {
                    let raw =
                        press.offset + axis.component(point) - axis.component(press.origin.point);
                    let clamped = raw.clamp(lo, hi);
                    let over = raw - clamped;
                    let band = if let DragBounds::Elastic(dimension) = bounds
                        && dimension > 0.
                    {
                        dimension * (1. - 1. / (over.abs() * 0.55 / dimension + 1.))
                    } else {
                        0.
                    };
                    self.shown = clamped + over.signum() * band;
                    *target = self.shown;
                }
            }
            cx.jump(KEY, self.shown);
            if down {
                return self.shown;
            }
            if press.dragged || press.caught {
                let projected = if released.is_some() {
                    velocity = press.velocity(now, axis);
                    self.shown + 0.499 * velocity
                } else {
                    press.offset
                };
                *target = snap(projected.clamp(lo, hi));
            }
            self.press = None;
        }
        *target = target.clamp(lo, hi);
        self.shown = cx.spring(
            KEY,
            *target,
            SpringOptions {
                velocity,
                ..Default::default()
            },
        );
        if matches!(bounds, DragBounds::Rigid) {
            self.shown = self.shown.clamp(lo, hi);
        }
        self.moving = !cx.settled(KEY);
        self.shown
    }
}
