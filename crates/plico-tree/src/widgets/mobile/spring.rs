use std::time::Duration;

use plico_renderer::{
    PointerButton, PointerEvent, PointerPhase, PointerType, platform::event::PointerId,
};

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
    pointer: Option<PointerId>,
    pub dragging: bool,
    locked: bool,
    start: [f32; 2],
    pub start_position: f32,
    last_along: f32,
    last_move: Option<Duration>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DragMode {
    Horizontal,
    /// Wheel pickers own the vertical axis immediately, including tap releases.
    Wheel,
    /// Leave taps to the row content until horizontal motion wins.
    SwipeRow,
    /// A vertical sheet yields to its children until it crosses the grab threshold.
    Sheet,
}

impl DragMode {
    fn along(self, event: &PointerEvent) -> f32 {
        if matches!(self, Self::Sheet | Self::Wheel) {
            event.position.y as f32
        } else {
            event.position.x as f32
        }
    }
}

pub(super) enum DragStep {
    Move(f32),
    Release(f32),
    Tap,
    Cancel,
    Respond(EventResult),
}

fn primary_or_touch(event: &PointerEvent) -> bool {
    event.button == Some(PointerButton::Primary)
        || event.properties.pointer_type == PointerType::Touch
}

impl AxisDrag {
    fn begin(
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

    pub(super) fn observe_down(
        &mut self,
        event: &PointerEvent,
        now: Duration,
        spring: &mut DragSpring,
        mode: DragMode,
    ) {
        let busy = match mode {
            DragMode::Horizontal | DragMode::Sheet | DragMode::Wheel => self.dragging,
            DragMode::SwipeRow => self.pointer.is_some(),
        };
        if !busy && primary_or_touch(event) {
            self.begin(event, now, spring, mode.along(event), false);
        }
    }

    pub(super) fn pointer_step(
        &mut self,
        event: &PointerEvent,
        now: Duration,
        spring: &mut DragSpring,
        sign: f32,
        mode: DragMode,
    ) -> DragStep {
        if event.phase == PointerPhase::Down {
            let immediate = mode != DragMode::SwipeRow;
            if (!immediate && self.pointer.is_some()) || !primary_or_touch(event) {
                return DragStep::Respond(EventResult::IGNORED);
            }
            self.begin(event, now, spring, mode.along(event), immediate);
            self.locked = mode == DragMode::Wheel;
            return DragStep::Respond(EventResult::HANDLED);
        }
        if self.pointer != Some(event.properties.id) {
            return DragStep::Respond(EventResult::IGNORED);
        }
        match event.phase {
            PointerPhase::Move => {
                let dx = event.position.x as f32 - self.start[0];
                let dy = event.position.y as f32 - self.start[1];
                let (along, cross) = if matches!(mode, DragMode::Sheet | DragMode::Wheel) {
                    (dy, dx)
                } else {
                    (dx, dy)
                };
                let touch = event.properties.pointer_type == PointerType::Touch;
                if let Some(result) = self.wait_for_lock(along.abs(), cross.abs(), touch, mode) {
                    return DragStep::Respond(result);
                }
                if let Some(velocity) = self.sample(now, mode.along(event), sign) {
                    spring.velocity = velocity;
                }
                DragStep::Move(self.start_position + along * sign)
            }
            PointerPhase::Up => {
                let moved = match mode {
                    DragMode::Horizontal | DragMode::Sheet | DragMode::Wheel => self.locked,
                    DragMode::SwipeRow => self.dragging,
                };
                self.end();
                if !moved {
                    return DragStep::Tap;
                }
                let velocity = self.release_velocity(now, spring.velocity);
                spring.start_settle(now, velocity);
                DragStep::Release(velocity)
            }
            PointerPhase::Cancel => {
                self.end();
                spring.start_settle(now, 0.);
                DragStep::Cancel
            }
            _ => DragStep::Respond(EventResult::IGNORED),
        }
    }

    pub(super) fn end(&mut self) -> bool {
        let was_locked = self.locked;
        self.pointer = None;
        self.dragging = false;
        self.locked = false;
        was_locked
    }

    /// Keep axis arbitration independent of each control's bounds and snap targets.
    fn wait_for_lock(
        &mut self,
        along: f32,
        cross: f32,
        touch: bool,
        mode: DragMode,
    ) -> Option<EventResult> {
        if self.locked {
            return None;
        }
        let sheet = mode == DragMode::Sheet;
        let threshold = if sheet {
            super::sheet::DRAG_THRESHOLD
        } else {
            6.
        };
        if cross > threshold && cross > along {
            self.end();
            return Some(EventResult::IGNORED);
        }
        let lock = if sheet {
            along > threshold
        } else {
            along >= threshold || (touch && along > cross && along > 2.)
        };
        if lock {
            self.locked = true;
            self.dragging = true;
            None
        } else if sheet && !self.dragging {
            Some(EventResult::IGNORED)
        } else {
            Some(EventResult::HANDLED)
        }
    }

    fn sample(&mut self, now: Duration, along: f32, sign: f32) -> Option<f32> {
        let delta = (along - self.last_along) * sign;
        self.last_along = along;
        let elapsed = now.saturating_sub(self.last_move.replace(now)?);
        if elapsed <= Duration::from_micros(100) {
            return None;
        }
        Some(delta / elapsed.as_secs_f32())
    }

    fn release_velocity(&self, now: Duration, velocity: f32) -> f32 {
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

/// Prefer the first stop when two are equally close.
pub(super) fn nearest_stop(stops: &[f32], projected: f32) -> usize {
    let mut best = 0;
    let mut distance = (projected - stops[0]).abs();
    for (i, &stop) in stops.iter().enumerate().skip(1) {
        let d = (projected - stop).abs();
        if d < distance {
            best = i;
            distance = d;
        }
    }
    best
}
