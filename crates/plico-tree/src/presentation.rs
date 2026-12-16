//! Retained placement channels follow MyGO ui/pose.go at e577a4d7 (MIT).
//! See licenses/MyGo-MIT.txt.
mod live;
pub(crate) use live::LiveBindings;
pub(crate) use live::LiveEffects;
pub use live::LivePose;

use std::time::Duration;

use kurbo::{TranslateScale, Vec2};
use plico::{Animation, ValueChannel};

use crate::{DirtyFlags, NodeId, Point, Size, tree::TreeInner};

/// Translation, uniform center scaling, group opacity and blur in the paint tree.
/// Layout keeps using the node's untransformed size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presentation {
    translation: [f32; 2],
    pub(crate) scale: f32,
    pub(crate) opacity: f32,
    pub(crate) blur: f32,
}

impl Default for Presentation {
    fn default() -> Self {
        Self {
            translation: [0.; 2],
            scale: 1.,
            opacity: 1.,
            blur: 0.,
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
        if scale.is_finite() && scale >= 0. {
            self.scale = scale;
        }
        self
    }

    pub fn with_opacity(mut self, value: f32) -> Self {
        if value.is_finite() {
            self.opacity = value.clamp(0., 1.);
        }
        self
    }

    /// Gaussian standard deviation in logical units.
    pub fn blurred(mut self, sigma: f32) -> Self {
        if sigma.is_finite() {
            self.blur = sigma.clamp(0., 64.);
        }
        self
    }

    pub(crate) fn same_transform(self, other: Self) -> bool {
        self.translation == other.translation && self.scale == other.scale
    }

    pub(crate) fn translation(self) -> [f32; 2] {
        self.translation
    }

    pub(crate) fn text_motion(self, rest: [f32; 2]) -> Vec2 {
        if self.scale != 1. || self.translation == rest {
            return Vec2::ZERO;
        }
        Vec2::new(
            f64::from(self.translation[0]) - f64::from(rest[0]),
            f64::from(self.translation[1]) - f64::from(rest[1]),
        )
    }

    pub(crate) fn placement(self, origin: Point, size: Size) -> TranslateScale {
        let [x, y] = self.translation;
        let offset = Vec2::new(
            f64::from(origin.x) + f64::from(x),
            f64::from(origin.y) + f64::from(y),
        );
        if self.scale == 1. {
            return TranslateScale::translate(offset);
        }
        let scale = f64::from(self.scale);
        let center =
            Vec2::new(f64::from(size.width), f64::from(size.height)) * (0.5 * (1. - scale));
        TranslateScale::new(offset + center, scale)
    }
}

/// Active channels live beside the arena only while a declared pose is moving.
pub(crate) struct PlacementMotion {
    channels: [ValueChannel; 5],
    target: Presentation,
    animation: Animation,
}

impl PlacementMotion {
    fn new(from: Presentation, target: Presentation, animation: Animation, now: Duration) -> Self {
        let [x, y] = from.translation;
        Self {
            channels: [x, y, from.scale, from.opacity, from.blur]
                .map(|value| ValueChannel::new(value, now)),
            target,
            animation,
        }
    }

    fn sample(&mut self, now: Duration, reduced: bool) -> (Presentation, bool) {
        let [x, y] = self.target.translation;
        let [horizontal, vertical, scale, opacity, blur] = &mut self.channels;
        let spatial = Animation {
            non_motion: false,
            ..self.animation
        };
        let (x, tx) = horizontal.sample(now, x, spatial, reduced);
        let (y, ty) = vertical.sample(now, y, spatial, reduced);
        let (scale, ts) = scale.sample(now, self.target.scale, spatial, reduced);
        let (opacity, ta) = opacity.sample(now, self.target.opacity, self.animation, reduced);
        let (blur, tb) = blur.sample(now, self.target.blur, self.animation, reduced);
        let moving = tx || ty || ts || ta || tb;
        let value = if moving {
            Presentation::default()
                .translated(x, y)
                .scaled(scale.max(0.))
                .with_opacity(opacity)
                .blurred(blur)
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
        animation: Animation,
        now: Duration,
    ) {
        let reduced = self.display_preferences.reduce_motion;
        if reduced && !animation.non_motion {
            self.presentation_motions.remove(&id);
            self.settle_text_phase(id, target);
            self.apply_presentation(id, target);
            return;
        }
        let current = self.base_presentation(id);
        if current == target && !self.presentation_motions.contains_key(&id) {
            return;
        }
        let motion = self
            .presentation_motions
            .entry(id)
            .or_insert_with(|| PlacementMotion::new(current, target, animation, now));
        motion.target = target;
        motion.animation = animation;
        let (value, moving) = motion.sample(now, reduced);
        if !moving {
            self.presentation_motions.remove(&id);
            self.settle_text_phase(id, value);
        }
        self.apply_presentation(id, value);
    }

    pub(crate) fn cancel_presentation_motion(&mut self, id: NodeId) {
        if self.presentation_motions.remove(&id).is_some() {
            self.settle_text_phase(id, self.pod(id).presentation);
        }
    }

    fn settle_text_phase(&mut self, id: NodeId, value: Presentation) {
        let pod = self.pod_mut(id);
        let rest = std::mem::replace(&mut pod.text_rest, value.translation());
        if pod.presentation.text_motion(rest) != pod.presentation.text_motion(pod.text_rest)
            && let Some(parent) = pod.parent
        {
            self.mark_dirty(parent, DirtyFlags::PAINT);
        }
    }

    pub(crate) fn sample_presentations(&mut self, now: Duration) {
        if self.presentation_motions.is_empty() {
            return;
        }
        let reduced = self.display_preferences.reduce_motion;
        let mut motions = std::mem::take(&mut self.presentation_motions);
        motions.retain(|&id, motion| {
            let (value, moving) = motion.sample(now, reduced);
            if !moving {
                self.settle_text_phase(id, value);
            }
            self.apply_presentation(id, value);
            moving
        });
        self.presentation_motions = motions;
    }
}
