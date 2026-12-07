//! Retained placement channels follow MyGO ui/pose.go at e577a4d7 (MIT).
//! See licenses/MyGo-MIT.txt.
use std::time::Duration;

use kurbo::{Affine, Vec2};
use plico::{Animation, ValueChannel};

use crate::{NodeId, Point, Size, tree::TreeInner};

/// Positive uniform scaling about the node's center and translation in
/// logical pixels. Layout keeps using the node's untransformed size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presentation {
    translation: [f32; 2],
    scale: f32,
}

impl Default for Presentation {
    fn default() -> Self {
        Self {
            translation: [0.; 2],
            scale: 1.,
        }
    }
}

impl Presentation {
    pub fn translated(mut self, x: f32, y: f32) -> Self {
        if x.is_finite() && y.is_finite() {
            self.translation = [x, y];
        }
        self
    }

    pub fn scaled(mut self, scale: f32) -> Self {
        if scale.is_finite() && scale > 0. {
            self.scale = scale;
        }
        self
    }

    pub(crate) fn placement(self, origin: Point, size: Size) -> Affine {
        let [x, y] = self.translation;
        let offset = Vec2::new(
            f64::from(origin.x) + f64::from(x),
            f64::from(origin.y) + f64::from(y),
        );
        if self.scale == 1. {
            return Affine::translate(offset);
        }
        let scale = f64::from(self.scale);
        let center =
            Vec2::new(f64::from(size.width), f64::from(size.height)) * (0.5 * (1. - scale));
        Affine::translate(offset + center) * Affine::scale(scale)
    }
}

/// Active channels live beside the arena only while a declared pose is moving.
pub(crate) struct PlacementMotion {
    channels: [ValueChannel; 3],
    target: Presentation,
    animation: Animation,
}

impl PlacementMotion {
    fn new(from: Presentation, target: Presentation, animation: Animation, now: Duration) -> Self {
        let [x, y] = from.translation;
        Self {
            channels: [x, y, from.scale].map(|value| ValueChannel::new(value, now)),
            target,
            animation,
        }
    }

    fn sample(&mut self, now: Duration, reduced: bool) -> (Presentation, bool) {
        let [x, y] = self.target.translation;
        let [horizontal, vertical, scale] = &mut self.channels;
        let (x, tx) = horizontal.sample(now, x, self.animation, reduced);
        let (y, ty) = vertical.sample(now, y, self.animation, reduced);
        let (scale, ts) = scale.sample(now, self.target.scale, self.animation, reduced);
        let moving = tx || ty || ts;
        let value = if moving {
            Presentation::default()
                .translated(x, y)
                .scaled(scale.max(0.001))
        } else {
            self.target
        };
        (value, moving)
    }
}

impl TreeInner {
    pub(crate) fn animate_presentation(
        &mut self,
        id: NodeId,
        target: Presentation,
        mut animation: Animation,
        now: Duration,
    ) {
        let reduced = self.display_preferences.reduce_motion;
        animation.non_motion = false;
        if reduced {
            self.presentation_motions.remove(&id);
            self.apply_presentation(id, target);
            return;
        }
        let current = self.pod(id).presentation;
        if current == target && !self.presentation_motions.contains_key(&id) {
            return;
        }
        let motion = self
            .presentation_motions
            .entry(id)
            .or_insert_with(|| PlacementMotion::new(current, target, animation, now));
        motion.target = target;
        motion.animation = animation;
        let (value, moving) = motion.sample(now, false);
        if !moving {
            self.presentation_motions.remove(&id);
        }
        self.apply_presentation(id, value);
    }

    pub(crate) fn sample_presentations(&mut self, now: Duration) {
        if self.presentation_motions.is_empty() {
            return;
        }
        let reduced = self.display_preferences.reduce_motion;
        let mut motions = std::mem::take(&mut self.presentation_motions);
        motions.retain(|&id, motion| {
            let (value, moving) = motion.sample(now, reduced);
            self.apply_presentation(id, value);
            moving
        });
        self.presentation_motions = motions;
    }
}
