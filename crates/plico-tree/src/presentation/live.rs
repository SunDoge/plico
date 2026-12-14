//! Paint-time composition follows MyGO ui/live.go at 492277acc (MIT,
//! licenses/MyGo-MIT.txt). Animated tracks are snapshots on the host clock.
use std::time::Duration;

use plico::Animated;
use rustc_hash::{FxHashMap, FxHashSet};

use super::Presentation;
use crate::{NodeId, tree::TreeInner};

/// Independent translation and uniform scale tracks for a retained subtree.
/// Translation adds to the styled offset and scale multiplies the styled scale.
/// Pass the same snapshot to multiple elements to synchronize their motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LivePose {
    pub x: Animated,
    pub y: Animated,
    pub scale: Animated,
}

impl Default for LivePose {
    fn default() -> Self {
        Self {
            x: Animated::new(0.),
            y: Animated::new(0.),
            scale: Animated::new(1.),
        }
    }
}

pub(crate) struct LiveEffects {
    pub pose: LivePose,
    pub opacity: Animated,
    base: Presentation,
    sampled: Presentation,
}

impl Default for LiveEffects {
    fn default() -> Self {
        Self {
            pose: LivePose::default(),
            opacity: Animated::new(1.),
            base: Presentation::default(),
            sampled: Presentation::default(),
        }
    }
}

impl LiveEffects {
    fn sample(&mut self, now: Duration, reduced: bool) -> bool {
        let LivePose { x, y, scale } = &mut self.pose;
        if reduced {
            for track in [&mut *x, &mut *y, &mut *scale] {
                track.set_reduced(true);
            }
        }
        self.sampled = Presentation::default()
            .translated(x.value(now) as f32, y.value(now) as f32)
            .scaled((scale.value(now) as f32).max(0.))
            .with_opacity(self.opacity.value(now) as f32);
        x.active(now) || y.active(now) || scale.active(now) || self.opacity.active(now)
    }

    fn composed(&self) -> Presentation {
        let [x, y] = self.base.translation;
        let [dx, dy] = self.sampled.translation;
        self.base
            .translated(x + dx, y + dy)
            .scaled(self.base.scale * self.sampled.scale)
            .with_opacity(self.base.opacity * self.sampled.opacity)
    }
}

#[derive(Default)]
pub(crate) struct LiveBindings {
    bound: FxHashMap<NodeId, Box<LiveEffects>>,
    pub active: FxHashSet<NodeId>,
}

impl LiveBindings {
    pub fn is_bound(&self, id: NodeId) -> bool {
        !self.bound.is_empty() && self.bound.contains_key(&id)
    }

    pub fn remove(&mut self, id: NodeId) {
        self.bound.remove(&id);
        self.active.remove(&id);
    }

    pub fn compose(&mut self, id: NodeId, base: Presentation) -> Presentation {
        if let Some(track) = self.bound.get_mut(&id) {
            track.base = base;
            track.composed()
        } else {
            base
        }
    }
}

impl TreeInner {
    pub(crate) fn base_presentation(&self, id: NodeId) -> Presentation {
        self.live
            .bound
            .get(&id)
            .map_or_else(|| self.pod(id).presentation, |track| track.base)
    }

    pub(crate) fn bind_live(
        &mut self,
        id: NodeId,
        effects: Option<Box<LiveEffects>>,
        now: Duration,
    ) {
        if let Some(mut effects) = effects {
            effects.base = self.base_presentation(id);
            if effects.sample(now, self.display_preferences.reduce_motion) {
                self.live.active.insert(id);
            } else {
                self.live.active.remove(&id);
            }
            let value = effects.composed();
            self.live.bound.insert(id, effects);
            self.apply_composed_presentation(id, value);
        } else if let Some(previous) = self.live.bound.remove(&id) {
            self.live.active.remove(&id);
            self.apply_composed_presentation(id, previous.base);
        }
    }

    pub(crate) fn sample_live(&mut self, now: Duration) {
        if self.live.active.is_empty() {
            return;
        }
        let mut active = std::mem::take(&mut self.live.active);
        active.retain(|&id| {
            let Some(track) = self.live.bound.get_mut(&id) else {
                return false;
            };
            let moving = track.sample(now, self.display_preferences.reduce_motion);
            let value = track.composed();
            self.apply_composed_presentation(id, value);
            moving
        });
        self.live.active = active;
    }
}
