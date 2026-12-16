//! World geometry for full layout passes and moving presentation subtrees.

use kurbo::{Rect, TranslateScale};

use super::{DirtyFlags, NodeId, TreeInner, glyph_raster};

// Like MyGO's flowindex.go (492277acc), narrow long ordered flows by axis.
// Reuse the mounted children and their world bounds instead of copying spans.
#[derive(Clone, Copy, Default)]
pub(crate) enum HitAxis {
    #[default]
    Unknown,
    Unordered,
    Vertical,
    Horizontal,
}

impl TreeInner {
    pub(super) fn hit_candidates<'a>(
        &self,
        pod: &'a super::WidgetPod,
        point: kurbo::Point,
    ) -> &'a [(super::Key, NodeId)] {
        let children = &pod.children;
        if children.len() < 32 {
            return children;
        }
        let axis = self.ordered_axis(pod);
        if matches!(axis, HitAxis::Unordered) {
            return children;
        }
        // Disjoint intervals, with the same exclusive far edge as Rect::contains.
        // The normal hit test still checks gaps, the other axis and widget policy.
        let index = children.partition_point(|&(_, id)| {
            let rect = self.pod(id).world_rect;
            match axis {
                HitAxis::Vertical => rect.y1 <= point.y,
                HitAxis::Horizontal => rect.x1 <= point.x,
                _ => unreachable!(),
            }
        });
        &children[index..(index + 1).min(children.len())]
    }

    fn ordered_axis(&self, pod: &super::WidgetPod) -> HitAxis {
        match pod.hit_axis.get() {
            HitAxis::Unknown => {
                let axis = self.flow_axis(&pod.children);
                pod.hit_axis.set(axis);
                axis
            }
            axis => axis,
        }
    }

    /// For a clip owned by the parent itself. An ancestor clip could move
    /// independently of this cached local scene, so it must not be baked in.
    pub(crate) fn clipped_flow(&self, id: NodeId) -> Option<std::ops::Range<usize>> {
        let parent = self.pod(id);
        let children = &parent.children;
        if children.len() < 32 {
            return None;
        }
        // Geometry is retained. Check paint eligibility separately because an
        // elevation or material can change without triggering placement.
        if !children.iter().all(|&(_, child)| {
            let p = self.pod(child);
            p.presentation == crate::Presentation::default()
                && p.widget
                    .as_deref()
                    .and_then(|w| w.as_any().downcast_ref::<crate::widgets::FlexWidget>())
                    .is_some_and(|w| w.bounded_ink())
        }) {
            return None;
        }
        let axis = self.ordered_axis(parent);
        if matches!(axis, HitAxis::Unordered) {
            return None;
        }
        let span = |r: Rect| match axis {
            HitAxis::Vertical => (r.y0, r.y1),
            HitAxis::Horizontal => (r.x0, r.x1),
            _ => unreachable!(),
        };
        let (lo, hi) = span(parent.world_rect);
        // Allow border snapping and antialiasing around the clipped edges.
        let pad = 2. * parent.world_scale.max(1. / self.device_scale);
        let first = children.partition_point(|&(_, id)| span(self.pod(id).world_rect).1 < lo - pad);
        let end = children.partition_point(|&(_, id)| span(self.pod(id).world_rect).0 <= hi + pad);
        (first <= end && (first > 0 || end < children.len())).then_some(first..end)
    }

    // Only inspect a large flow once an event actually reaches it. Overlays and
    // detached popups can move independently of the parent's placement pass.
    fn flow_axis(&self, children: &[(super::Key, NodeId)]) -> HitAxis {
        let mut vertical = true;
        let mut horizontal = true;
        let mut previous = kurbo::Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for &(_, id) in children {
            let pod = self.pod(id);
            if pod.layout_hidden
                || self.relocated_popups.contains_key(&id)
                || pod.widget.as_deref().is_some_and(crate::Widget::is_overlay)
            {
                return HitAxis::Unordered;
            }
            let rect = pod.world_rect;
            vertical &= previous.y <= rect.y0 && rect.y0 <= rect.y1;
            horizontal &= previous.x <= rect.x0 && rect.x0 <= rect.x1;
            if !vertical && !horizontal {
                return HitAxis::Unordered;
            }
            previous = kurbo::Point::new(rect.x1, rect.y1);
        }
        if vertical {
            HitAxis::Vertical
        } else {
            HitAxis::Horizontal
        }
    }

    pub(super) fn compute_world_rects(
        &mut self,
        id: NodeId,
        parent: TranslateScale,
        collect_overlays: bool,
    ) {
        if collect_overlays && self.pod(id).layout_motion.is_some() {
            self.resolve_layout_motion(id, parent);
        }
        let (transform, repaint) = self.pod_mut(id).place_world(parent);
        self.placement_visits += 1;
        if repaint {
            self.mark_dirty(id, DirtyFlags::PAINT);
        }
        self.place_descendants(id, transform, collect_overlays);
    }

    fn place_descendants(&mut self, id: NodeId, parent: TranslateScale, collect_overlays: bool) {
        // Placement never changes child order. Resolve each child once and
        // finish leaves here, without another arena lookup and stack frame.
        let relocated = !self.relocated_popups.is_empty();
        for index in 0..self.pod(id).children.len() {
            let child = self.pod(id).children[index].1;
            if relocated && self.relocated_popups.contains_key(&child) {
                continue;
            }
            let pod = self.pod_mut(child);
            if pod.layout_hidden {
                continue;
            }
            if let Some(widget) = pod.widget.as_deref().filter(|widget| widget.is_overlay()) {
                if collect_overlays && widget.overlay_present() && !self.is_inert(id) {
                    self.overlays.push(child);
                }
                continue;
            }
            let pod = if collect_overlays && pod.layout_motion.is_some() {
                self.resolve_layout_motion(child, parent);
                self.pod_mut(child)
            } else {
                pod
            };
            let (transform, repaint) = pod.place_world(parent);
            let leaf = pod.children.is_empty();
            self.placement_visits += 1;
            if repaint {
                self.mark_dirty(child, DirtyFlags::PAINT);
            }
            if !leaf {
                self.place_descendants(child, transform, collect_overlays);
            }
        }
    }

    pub(super) fn refresh_moved_subtrees(&mut self) {
        let mut roots = std::mem::take(&mut self.placement_roots);
        for &id in &roots {
            let Some(pod) = self.get_pod(id) else {
                continue;
            };
            if pod.layout_hidden {
                continue;
            }
            let parent = pod.parent;
            // An inactive router page can still paint while it moves behind the active page.
            let covered = std::iter::successors(parent, |&id| self.pod(id).parent)
                .any(|ancestor| roots.contains(&ancestor) || self.pod(ancestor).layout_hidden);
            if !covered {
                if let Some(parent) = parent {
                    self.pod(parent).hit_axis.set(HitAxis::Unknown);
                }
                let transform = parent.map_or(TranslateScale::scale(1.), |parent| {
                    let pod = self.pod(parent);
                    TranslateScale::new(pod.world_rect.origin().to_vec2(), pod.world_scale)
                });
                self.compute_world_rects(id, transform, false);
            }
        }
        roots.clear();
        self.placement_roots = roots;
    }
}

impl super::WidgetPod {
    fn place_world(&mut self, parent: TranslateScale) -> (TranslateScale, bool) {
        let (origin, size) = self.displayed_box();
        let transform = parent * self.presentation.placement(origin, size);
        let scale = transform.scale;
        let kurbo::Vec2 { x, y } = transform.translation;
        let bounds = Rect::new(
            x,
            y,
            x + f64::from(size.width) * scale,
            y + f64::from(size.height) * scale,
        );
        let repaint = self.widget.as_deref().is_some_and(|widget| {
            (bounds != self.world_rect && widget.tracks_world_rect())
                || (glyph_raster(self.world_scale) != glyph_raster(scale)
                    && widget.tracks_glyph_hinting())
        });
        self.hit_axis.set(HitAxis::Unknown);
        self.world_rect = bounds;
        self.world_scale = scale;
        (transform, repaint)
    }
}
