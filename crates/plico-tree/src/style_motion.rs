//! Retained style interpolation. Unlike presentation motion, a changed
//! geometry sample participates in the normal layout and hit-test pass.

use std::time::Duration;

use plico::{Animation, ValueChannel};

use crate::{DirtyFlags, NodeId, Theme, Widget, style::BoxStyle, tree::TreeInner};

mod values;
use values::PropertyFlight;

pub(crate) struct StyleMotion {
    from: BoxStyle,
    to: BoxStyle,
    reversed: bool,
    animation: Animation,
    progress: ValueChannel,
    properties: Option<PropertyFlight>,
}

impl StyleMotion {
    fn target(&self) -> BoxStyle {
        if self.reversed { self.from } else { self.to }
    }

    fn source(&self) -> BoxStyle {
        if self.reversed { self.to } else { self.from }
    }

    fn sample(&mut self, now: Duration, theme: &Theme, reduced: bool) -> (BoxStyle, bool) {
        if let Some(properties) = &mut self.properties {
            return properties.sample(self.from, self.to, now, theme, reduced);
        }
        let goal = if self.reversed { 0. } else { 1. };
        let (amount, active) = self.progress.sample(now, goal, self.animation, reduced);
        let style = if active {
            self.style_at(amount, theme)
        } else {
            self.target()
        };
        (style, active)
    }

    fn retarget_properties(
        &mut self,
        target: BoxStyle,
        now: Duration,
        theme: &Theme,
        animation: Animation,
    ) -> (BoxStyle, bool) {
        let (current, active) = self.sample(now, theme, false);
        let mut properties = self.properties.take().unwrap_or_else(|| {
            let goal = if self.reversed { 0. } else { 1. };
            let (position, _) = self.progress.sample(now, goal, self.animation, false);
            if active {
                PropertyFlight::from_curve(self.from, self.to, theme, self.progress, position)
            } else {
                PropertyFlight::default()
            }
        });

        self.from = current;
        self.to = target;
        self.reversed = false;
        self.animation = animation;
        let sample = properties.retarget(current, target, now, theme, animation);
        self.properties = Some(properties);
        sample
    }

    fn style_at(&self, amount: f32, theme: &Theme) -> BoxStyle {
        if amount == 1. && !self.reversed {
            return self.to;
        }
        values::mix(self.from, self.to, self.reversed, theme, |property| {
            property.interpolate(amount)
        })
    }
}

fn geometry_changed(old: BoxStyle, new: BoxStyle) -> bool {
    old.width != new.width
        || old.height != new.height
        || old.min_width != new.min_width
        || old.min_height != new.min_height
        || old.max_width != new.max_width
        || old.max_height != new.max_height
        || old.inset_left != new.inset_left
        || old.inset_right != new.inset_right
        || old.inset_top != new.inset_top
        || old.inset_bottom != new.inset_bottom
        || old.padding != new.padding
        || old.margin != new.margin
        || old.gap != new.gap
        || old.border_width != new.border_width
        || old.aspect_ratio != new.aspect_ratio
        || old.box_sizing != new.box_sizing
}

fn style_dirty(old: BoxStyle, new: BoxStyle) -> DirtyFlags {
    if geometry_changed(old, new) {
        DirtyFlags::LAYOUT_PAINT
    } else if old != new {
        DirtyFlags::PAINT
    } else {
        DirtyFlags::empty()
    }
}

impl TreeInner {
    fn stop_style_motion(&mut self, id: NodeId) {
        self.style_motions.remove(&id);
        self.pod_mut(id).style_motion_active = false;
    }

    /// Let reconciliation compare declarations while retaining the current sample.
    #[inline]
    pub(crate) fn begin_style_update(&mut self, id: NodeId, enabled: bool) -> Option<BoxStyle> {
        if !enabled {
            if self.pod(id).style_motion_active {
                self.stop_style_motion(id);
            }
            return None;
        }
        self.restore_style_target(id)
    }

    fn restore_style_target(&mut self, id: NodeId) -> Option<BoxStyle> {
        let target = self.style_motions.get(&id).map(StyleMotion::target);
        let style = self.pod_mut(id).as_widget_mut()?.animated_box_style()?;
        let sample = *style;
        if let Some(target) = target {
            *style = target;
        }
        Some(sample)
    }

    pub(crate) fn finish_style_update(
        &mut self,
        id: NodeId,
        from: BoxStyle,
        animation: Animation,
        now: Duration,
        theme: &Theme,
    ) -> DirtyFlags {
        let reduced = self.display_preferences.reduce_motion;
        let target = *self.sampled_box_style(id);
        // FLIP needs the final layout in this pass. Do not also tween its
        // lengths through Taffy when the caller animates the surface paint.
        let from = if self
            .pod(id)
            .layout_motion
            .as_deref()
            .is_some_and(|motion| motion.resize)
        {
            BoxStyle {
                radius: from.radius,
                corner_smoothing: from.corner_smoothing,
                opacity: from.opacity,
                background: from.background,
                border_color: from.border_color,
                ..target
            }
        } else {
            from
        };
        let mut start = from;
        if !reduced && let Some(motion) = self.style_motions.get_mut(&id) {
            if motion.target() == target && motion.animation == animation {
                *self.sampled_box_style(id) = from;
                return DirtyFlags::empty();
            }
            // Keep the same coordinate for an exact reversal, so the spring
            // can carry the velocity of every interpolated property.
            if animation.duration.is_zero() {
                let (next, active) = if motion.properties.is_none() && motion.source() == target {
                    motion.reversed = !motion.reversed;
                    motion.animation = animation;
                    motion.sample(now, theme, false)
                } else {
                    motion.retarget_properties(target, now, theme, animation)
                };
                *self.sampled_box_style(id) = next;
                if !active {
                    self.stop_style_motion(id);
                }
                return style_dirty(from, next) | self.style_placement_dirty(id);
            }
            start = motion.sample(now, theme, false).0;
        }
        self.stop_style_motion(id);
        if reduced {
            return style_dirty(from, target) | self.style_placement_dirty(id);
        }
        if start == target {
            return style_dirty(from, target) | self.style_placement_dirty(id);
        }
        let mut progress = ValueChannel::new(0.);
        progress.sample(now, 1., animation, false);
        let motion = StyleMotion {
            from: start,
            to: target,
            reversed: false,
            animation,
            progress,
            properties: None,
        };
        let first = motion.style_at(0., theme);
        if first != target {
            *self.sampled_box_style(id) = first;
            self.style_motions.insert(id, motion);
            self.pod_mut(id).style_motion_active = true;
        }
        style_dirty(from, first) | self.style_placement_dirty(id)
    }

    fn style_placement_dirty(&self, id: NodeId) -> DirtyFlags {
        let pod = self.pod(id);
        DirtyFlags::PLACEMENT.only_if(
            pod.as_widget()
                .is_some_and(|widget| widget.presentation() != pod.presentation),
        )
    }

    fn sampled_box_style(&mut self, id: NodeId) -> &mut BoxStyle {
        self.pod_mut(id)
            .as_widget_mut()
            .and_then(Widget::animated_box_style)
            .expect("a widget with an active style motion has a box style")
    }

    pub(crate) fn sample_styles(&mut self, now: Duration, theme: &Theme) -> bool {
        if self.style_motions.is_empty() {
            return false;
        }
        let reduced = self.display_preferences.reduce_motion;
        let mut motions = std::mem::take(&mut self.style_motions);
        let mut changed = false;
        motions.retain(|&id, motion| {
            let (next, active) = motion.sample(now, theme, reduced);
            let style = self.sampled_box_style(id);
            let previous = *style;
            let opacity_changed = previous.opacity != next.opacity;
            let mut dirty = style_dirty(previous, next);
            if !dirty.is_empty() {
                *style = next;
                if opacity_changed {
                    let placement = self.style_placement_dirty(id);
                    if !placement.is_empty()
                        && (BoxStyle {
                            opacity: next.opacity,
                            ..previous
                        }) == next
                    {
                        dirty = placement;
                    } else {
                        dirty |= placement;
                    }
                }
                self.mark_dirty(id, dirty);
                changed = true;
            }
            if !active {
                self.pod_mut(id).style_motion_active = false;
            }
            active
        });
        self.style_motions = motions;
        changed
    }
}
pub(crate) use values::mix_color;
