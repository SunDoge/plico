use std::time::Duration;

#[derive(Default)]
pub(super) struct DragSpring {
    pub position: f32,
    pub velocity: f32,
    pub last_time: Option<Duration>,
}

impl DragSpring {
    pub(super) const STANDARD: [f32; 2] = [380., 38.];
    pub(super) const DRAWER: [f32; 2] = [220., 29.];

    pub(super) fn new(position: f32) -> Self {
        Self {
            position,
            ..Self::default()
        }
    }

    pub(super) fn at_rest(&self, target: f32) -> bool {
        (self.position - target).abs() < 0.25 && self.velocity.abs() < 1.0
    }

    #[inline]
    pub(super) fn step(
        &mut self,
        [stiffness, damping]: [f32; 2],
        now: Duration,
        target: f32,
        dragging: bool,
        reduce_motion: bool,
    ) -> bool {
        if dragging {
            self.last_time = Some(now);
            return false;
        }
        if !reduce_motion && !self.at_rest(target) {
            let mut remaining = self
                .last_time
                .replace(now)
                .map_or(0., |prev| now.saturating_sub(prev).as_secs_f32().min(0.05));
            while remaining > 0. {
                let step = remaining.min(1. / 240.);
                let acceleration = -stiffness * (self.position - target) - damping * self.velocity;
                self.velocity += acceleration * step;
                self.position += self.velocity * step;
                remaining -= step;
            }
            if !self.at_rest(target) {
                return true;
            }
        }
        self.position = target;
        self.velocity = 0.;
        self.last_time = None;
        false
    }
}

pub(super) fn elastic(value: f32, min: f32, max: f32, span: f32) -> f32 {
    let span = span.max(120.);
    if value < min {
        let over = min - value;
        min - (over * span * 0.55) / (over + span * 0.55)
    } else if value > max {
        let over = value - max;
        max + (over * span * 0.55) / (over + span * 0.55)
    } else {
        value
    }
}
