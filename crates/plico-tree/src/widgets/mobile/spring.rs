use std::time::Duration;

use plico_renderer::{PointerEvent, PointerType, platform::event::PointerId};

use crate::EventResult;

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

    pub(super) fn start_settle(&mut self, now: Duration, velocity: f32) {
        self.velocity = velocity;
        self.last_time = Some(now);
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

/// Pointer tracking and velocity sampling shared by the mobile controls.
#[derive(Default)]
pub(super) struct AxisDrag {
    pub pointer: Option<PointerId>,
    pub dragging: bool,
    pub locked: bool,
    pub start: [f32; 2],
    pub start_position: f32,
    last_along: f32,
    last_move: Option<Duration>,
}

impl AxisDrag {
    pub(super) fn begin(
        &mut self,
        event: &PointerEvent,
        now: Duration,
        spring: &mut DragSpring,
        along: f32,
        dragging: bool,
    ) {
        *self = Self {
            pointer: Some(event.properties.id),
            dragging,
            locked: false,
            start: [event.position.x as f32, event.position.y as f32],
            start_position: spring.position,
            last_along: along,
            last_move: Some(now),
        };
        spring.velocity = 0.;
    }

    pub(super) fn begin_horizontal(
        &mut self,
        event: &PointerEvent,
        now: Duration,
        spring: &mut DragSpring,
        dragging: bool,
    ) {
        self.begin(event, now, spring, event.position.x as f32, dragging);
    }

    pub(super) fn track_horizontal(
        &mut self,
        event: &PointerEvent,
        now: Duration,
        spring: &mut DragSpring,
        sign: f32,
    ) -> Result<f32, EventResult> {
        let x = event.position.x as f32;
        let dx = x - self.start[0];
        let dy = event.position.y as f32 - self.start[1];
        let touch = event.properties.pointer_type == PointerType::Touch;
        if let Some(result) = self.wait_for_horizontal(dx, dy, touch) {
            return Err(result);
        }
        if let Some(velocity) = self.sample(now, x, sign) {
            spring.velocity = velocity;
        }
        Ok(self.start_position + dx * sign)
    }

    pub(super) fn end(&mut self) -> bool {
        let was_locked = self.locked;
        self.pointer = None;
        self.dragging = false;
        self.locked = false;
        was_locked
    }

    /// Yield to vertical scrolling until this gesture locks to the horizontal axis.
    fn wait_for_horizontal(&mut self, dx: f32, dy: f32, touch: bool) -> Option<EventResult> {
        const THRESHOLD: f32 = 6.;
        if self.locked {
            return None;
        }
        let dx = dx.abs();
        let dy = dy.abs();
        if dy > THRESHOLD && dy > dx {
            self.end();
            return Some(EventResult::IGNORED);
        }
        if dx >= THRESHOLD || (touch && dx > dy && dx > 2.) {
            self.locked = true;
            self.dragging = true;
            None
        } else {
            Some(EventResult::HANDLED)
        }
    }

    pub(super) fn sample(&mut self, now: Duration, along: f32, sign: f32) -> Option<f32> {
        let delta = (along - self.last_along) * sign;
        self.last_along = along;
        let seconds = now
            .saturating_sub(self.last_move.replace(now)?)
            .as_secs_f32();
        (seconds > 1e-4).then(|| delta / seconds)
    }

    pub(super) fn release_velocity(&self, now: Duration, velocity: f32) -> f32 {
        const STALE_VELOCITY: Duration = Duration::from_millis(50);
        if self
            .last_move
            .is_none_or(|time| now.saturating_sub(time) > STALE_VELOCITY)
        {
            0.
        } else {
            velocity
        }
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
