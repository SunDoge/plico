//! FLIP relative to the nearest animated ancestor. Like MyGO ui/transition.go (492277acc),
//! keep the last layout separate from the box shown on screen. Resolve
//! scroll displacement and explicit poses outside the layout transition.
use std::time::Duration;

use plico::{Animation, ValueChannel};

use super::{DirtyFlags, NodeId, Point, Size, TreeInner, WidgetPod};
use crate::widgets::ScrollWidget;

#[derive(Clone, Copy, PartialEq)]
struct Bounds {
    origin: Point,
    size: Size,
}

impl Bounds {
    fn values(self) -> [f32; 4] {
        [
            self.origin.x,
            self.origin.y,
            self.size.width,
            self.size.height,
        ]
    }
}

#[derive(Clone, Copy)]
struct Space {
    root: NodeId,
    offset: Point,
}

pub(crate) struct LayoutMotion {
    space: Space,
    pub(super) animation: Animation,
    pub(crate) resize: bool,
    in_scroll: bool,
    target: Option<Bounds>,
    // Only moving nodes own channels. Keep them across retargets for spring velocity.
    channels: Option<Box<[ValueChannel]>>,
    shown: Option<Bounds>,
}

impl LayoutMotion {
    fn destination(&self, origin: Point, rest: Point, size: Size) -> Bounds {
        let p = if self.in_scroll { rest } else { origin };
        Bounds {
            origin: Point::new(p.x + self.space.offset.x, p.y + self.space.offset.y),
            size: if self.resize { size } else { Size::ZERO },
        }
    }

    fn sample(&mut self, now: Duration) -> bool {
        let Some(channels) = &mut self.channels else {
            return false;
        };
        let target = self.target.unwrap();
        let mut moving = false;
        let mut values = target.values();
        for (channel, value) in channels.iter_mut().zip(&mut values) {
            let (sample, active) = channel.sample(now, *value, self.animation, false);
            *value = sample;
            moving |= active;
        }
        if moving {
            self.shown = Some(Bounds {
                origin: Point::new(values[0], values[1]),
                size: Size::new(values[2].max(0.), values[3].max(0.)),
            });
        } else {
            self.reset();
        }
        moving
    }

    pub(super) fn hide(&mut self) {
        self.target = None;
        self.reset();
    }

    fn reset(&mut self) {
        self.channels = None;
        self.shown = None;
    }
}

impl WidgetPod {
    pub(crate) fn displayed_box(&self) -> (Point, Size) {
        if let Some(motion) = &self.layout_motion
            && let Some(mut shown) = motion.shown
        {
            shown.origin.x -= motion.space.offset.x;
            shown.origin.y -= motion.space.offset.y;
            if motion.in_scroll {
                shown.origin.x += self.origin.x - self.layout_rest.x;
                shown.origin.y += self.origin.y - self.layout_rest.y;
            }
            (
                shown.origin,
                if motion.resize { shown.size } else { self.size },
            )
        } else {
            (self.origin, self.size)
        }
    }
}

impl TreeInner {
    // An auto-sized wrapper can move when its child changes size. Include
    // that movement once, stopping at a parent that owns its own transition.
    // Never fold a live scroll offset or an explicit pose into the layout.
    fn layout_space(&self, id: NodeId) -> Space {
        let mut root = self.pod(id).parent.unwrap_or(self.root);
        let mut offset = Point::ZERO;
        loop {
            let pod = self.pod(root);
            let Some(parent) = pod.parent else { break };
            if pod.layout_motion.is_some()
                || pod.widget_type == std::any::TypeId::of::<ScrollWidget>()
                || pod.widget.as_deref().is_some_and(crate::Widget::is_overlay)
            {
                break;
            }
            let origin = if self.pod(parent).widget_type == std::any::TypeId::of::<ScrollWidget>() {
                pod.layout_rest
            } else {
                pod.origin
            };
            offset.x += origin.x;
            offset.y += origin.y;
            root = parent;
        }
        Space { root, offset }
    }

    pub(crate) fn bind_layout_motion(&mut self, id: NodeId, config: Option<(Animation, bool)>) {
        let Some((animation, resize)) = config else {
            if self.pod_mut(id).layout_motion.take().is_some() && self.layout_active.remove(&id) {
                self.invalidate_layout_sample(id, true);
            }
            return;
        };
        animation.validate();
        if let Some(motion) = &mut self.pod_mut(id).layout_motion
            && motion.resize == resize
        {
            motion.animation = animation;
            return;
        }
        if self.layout_active.remove(&id) {
            self.invalidate_layout_sample(id, true);
        }
        let pod = self.pod(id);
        let in_scroll = pod.parent.is_some_and(|parent| {
            self.pod(parent).widget_type == std::any::TypeId::of::<ScrollWidget>()
        });
        let mut motion = Box::new(LayoutMotion {
            space: self.layout_space(id),
            animation,
            resize,
            in_scroll,
            target: None,
            channels: None,
            shown: None,
        });
        if pod.last_constraints.is_some() && !pod.layout_hidden {
            motion.target = Some(motion.destination(pod.origin, pod.layout_rest, pod.size));
        }
        self.pod_mut(id).layout_motion = Some(motion);
    }

    // Called after final placement, never during an intrinsic measurement.
    pub(super) fn resolve_layout_motion(
        &mut self,
        id: NodeId,
        parent_transform: kurbo::TranslateScale,
    ) {
        let instant = self.layout_instant || self.display_preferences.reduce_motion;
        let now = self.event_time;
        let space = self.layout_space(id);
        let handoff = if !instant && !self.matches.previous.is_empty() {
            self.match_source(id)
        } else {
            None
        };
        let pod = self.pod_mut(id);
        let Some(motion) = &mut pod.layout_motion else {
            return;
        };
        let previous = std::mem::replace(&mut motion.space, space);
        let target = motion.destination(pod.origin, pod.layout_rest, pod.size);
        if let Some(rect) = handoff.filter(|_| {
            motion.target.is_none() && parent_transform.scale > 0. && pod.presentation.scale > 0.
        }) {
            // Undo ancestor placement, then the destination's own centered pose.
            let local = parent_transform.inverse() * rect;
            let size = Size::new(
                local.width() as f32 / pod.presentation.scale,
                local.height() as f32 / pod.presentation.scale,
            );
            let offset = pod.presentation.placement(Point::ZERO, size).translation;
            motion.target = Some(Bounds {
                origin: Point::new(
                    (local.x0 - offset.x) as f32 + target.origin.x - pod.origin.x,
                    (local.y0 - offset.y) as f32 + target.origin.y - pod.origin.y,
                ),
                size,
            });
        } else if previous.root != space.root {
            motion.reset();
            motion.target = Some(target);
            self.layout_active.remove(&id);
            self.mark_dirty(id, DirtyFlags::PAINT);
            return;
        }
        let Some(old) = motion.target.replace(target) else {
            return;
        };
        if old == target || instant {
            if previous.offset != space.offset
                && let Some(parent) = pod.parent
            {
                self.mark_dirty(parent, DirtyFlags::PAINT);
            }
            return;
        }
        motion.channels.get_or_insert_with(|| {
            let count = if motion.resize { 4 } else { 2 };
            old.values()[..count]
                .iter()
                .map(|&v| ValueChannel::new(v, now))
                .collect()
        });
        let active = motion.sample(now);
        let resized = motion.resize && old.size != target.size;
        let parent = pod.parent;
        if active {
            self.layout_active.insert(id);
            if handoff.is_some() && !self.matches.flying.contains(&id) {
                self.matches.flying.push(id);
            }
        } else {
            self.layout_active.remove(&id);
        }
        // Already in the full placement walk. Only the fragment needs invalidation.
        self.mark_dirty(
            if resized { id } else { parent.unwrap_or(id) },
            DirtyFlags::PAINT,
        );
    }

    fn invalidate_layout_sample(&mut self, id: NodeId, resized: bool) {
        self.placement_roots.insert(id);
        let owner = if resized {
            id
        } else {
            self.pod(id).parent.unwrap_or(id)
        };
        self.mark_dirty(owner, DirtyFlags::PAINT);
    }

    pub(super) fn sample_layout_motions(&mut self, viewport: Size) {
        let window = (viewport, self.device_scale);
        self.layout_instant = self.layout_window.replace(window) != Some(window);
        if self.layout_active.is_empty() {
            return;
        }
        let instant = self.layout_instant || self.display_preferences.reduce_motion;
        let now = self.event_time;
        let mut active = std::mem::take(&mut self.layout_active);
        active.retain(|&id| {
            let pod = self.pod_mut(id);
            let (origin, size) = pod.displayed_box();
            let motion = pod.layout_motion.as_mut().unwrap();
            if instant || pod.layout_hidden {
                motion.reset();
            }
            let moving = motion.sample(now);
            let (new_origin, new_size) = pod.displayed_box();
            let resized = size != new_size;
            if resized || origin != new_origin {
                self.invalidate_layout_sample(id, resized);
            }
            moving
        });
        self.layout_active = active;
    }
}
