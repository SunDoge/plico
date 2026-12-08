//! Retained style interpolation. Unlike presentation motion, a changed
//! geometry sample participates in the normal layout and hit-test pass.

use std::time::Duration;

use plico::{Animation, ValueChannel};

use crate::{
    Color, DirtyFlags, Edges, Length, NodeId, Theme, Widget,
    style::{BoxStyle, resolve_color},
    tree::TreeInner,
};

pub(crate) struct StyleMotion {
    from: BoxStyle,
    target: BoxStyle,
    animation: Animation,
    progress: ValueChannel,
}

impl StyleMotion {
    fn style_at(&self, amount: f32, theme: &Theme) -> BoxStyle {
        if amount == 1. {
            return self.target;
        }
        let from = self.from;
        let to = self.target;
        let number = |start: f32, end: f32| start + (end - start) * amount;
        let extent = |start, end| match (start, end) {
            (Length::Px(start), Length::Px(end)) => Length::Px(number(start, end)),
            (Length::Percent(start), Length::Percent(end)) => Length::Percent(number(start, end)),
            _ => end,
        };
        let edges = |start: Edges<f32>, end: Edges<f32>| {
            Edges::new(
                number(start.top, end.top),
                number(start.right, end.right),
                number(start.bottom, end.bottom),
                number(start.left, end.left),
            )
        };
        let color = |start, end| match (start, end) {
            (Some(start), Some(end)) if start != end => {
                if amount == 0. {
                    return Some(start);
                }
                let start = resolve_color(theme, start).premultiply();
                let end = resolve_color(theme, end).premultiply();
                let [r, g, b, a] = start
                    .lerp_rect(end, amount.clamp(0., 1.))
                    .un_premultiply()
                    .to_rgba8()
                    .to_u8_array();
                Some(Color::rgba(r, g, b, a))
            }
            _ => end,
        };
        BoxStyle {
            width: extent(from.width, to.width),
            height: extent(from.height, to.height),
            min_width: extent(from.min_width, to.min_width),
            min_height: extent(from.min_height, to.min_height),
            max_width: extent(from.max_width, to.max_width),
            max_height: extent(from.max_height, to.max_height),
            inset_left: extent(from.inset_left, to.inset_left),
            inset_right: extent(from.inset_right, to.inset_right),
            inset_top: extent(from.inset_top, to.inset_top),
            inset_bottom: extent(from.inset_bottom, to.inset_bottom),
            padding: edges(from.padding, to.padding),
            margin: Edges::new(
                extent(from.margin.top, to.margin.top),
                extent(from.margin.right, to.margin.right),
                extent(from.margin.bottom, to.margin.bottom),
                extent(from.margin.left, to.margin.left),
            ),
            gap: number(from.gap, to.gap),
            aspect_ratio: match (from.aspect_ratio, to.aspect_ratio) {
                (Some(start), Some(end)) => Some(number(start, end).max(f32::MIN_POSITIVE)),
                _ => to.aspect_ratio,
            },
            border_width: number(from.border_width, to.border_width).max(0.),
            radius: number(from.radius, to.radius).max(0.),
            corner_smoothing: number(from.corner_smoothing, to.corner_smoothing).clamp(0., 1.),
            opacity: number(from.opacity, to.opacity).clamp(0., 1.),
            background: color(from.background, to.background),
            border_color: color(from.border_color, to.border_color),
            ..to
        }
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
        DirtyFlags::LAYOUT | DirtyFlags::PAINT
    } else if old != new {
        DirtyFlags::PAINT
    } else {
        DirtyFlags::empty()
    }
}

impl TreeInner {
    /// Let reconciliation compare declarations while retaining the current sample.
    pub(crate) fn begin_style_update(&mut self, id: NodeId) -> Option<BoxStyle> {
        let target = self.style_motions.get(&id).map(|motion| motion.target);
        let style = self
            .pod_mut(id)
            .widget
            .as_deref_mut()?
            .animated_box_style()?;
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
        if !reduced
            && let Some(motion) = self.style_motions.get(&id)
            && motion.target == target
            && motion.animation == animation
        {
            *self.sampled_box_style(id) = from;
            return DirtyFlags::empty();
        }
        self.style_motions.remove(&id);
        self.pod_mut(id).style_motion_active = false;
        if reduced {
            return style_dirty(from, target) | self.style_placement_dirty(id);
        }
        if from == target {
            return DirtyFlags::empty();
        }
        let mut progress = ValueChannel::new(0., now);
        progress.sample(now, 1., animation, false);
        let motion = StyleMotion {
            from,
            target,
            animation,
            progress,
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
        if pod
            .widget
            .as_deref()
            .is_some_and(|widget| widget.presentation() != pod.presentation)
        {
            DirtyFlags::PLACEMENT
        } else {
            DirtyFlags::empty()
        }
    }

    fn sampled_box_style(&mut self, id: NodeId) -> &mut BoxStyle {
        self.pod_mut(id)
            .widget
            .as_deref_mut()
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
            let (progress, active) = motion.progress.sample(now, 1., motion.animation, reduced);
            let next = motion.style_at(if active { progress } else { 1. }, theme);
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
