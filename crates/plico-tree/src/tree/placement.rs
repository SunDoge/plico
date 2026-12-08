//! World geometry for full layout passes and moving presentation subtrees.

use kurbo::{Affine, Rect};

use super::{DirtyFlags, NodeId, TreeInner, hint_glyphs_at_scale};

impl TreeInner {
    pub(super) fn compute_world_rects(
        &mut self,
        id: NodeId,
        parent: Affine,
        collect_overlays: bool,
    ) {
        self.placement_visits += 1;
        let (transform, children, repaint) = {
            let pod = self.pod_mut(id);
            let transform = parent * pod.placement();
            let [scale, _, _, _, x, y] = transform.as_coeffs();
            let bounds = Rect::new(
                x,
                y,
                x + f64::from(pod.size.width) * scale,
                y + f64::from(pod.size.height) * scale,
            );
            let repaint = pod.widget.as_deref().is_some_and(|widget| {
                (bounds != pod.world_rect && widget.tracks_world_rect())
                    || (hint_glyphs_at_scale(pod.world_scale) != hint_glyphs_at_scale(scale)
                        && widget.tracks_glyph_hinting())
            });
            pod.world_rect = bounds;
            pod.world_scale = scale;
            let children: Vec<_> = pod.children.iter().map(|&(_, child)| child).collect();
            (transform, children, repaint)
        };
        if repaint {
            self.mark_dirty(id, DirtyFlags::PAINT);
        }
        for child in children {
            let pod = self.pod(child);
            if pod.layout_hidden || self.relocated_popups.contains_key(&child) {
                continue;
            }
            if let Some(widget) = pod.widget.as_deref().filter(|widget| widget.is_overlay()) {
                if collect_overlays && widget.overlay_present() && !self.is_inert(id) {
                    self.overlays.push(child);
                }
            } else {
                self.compute_world_rects(child, transform, collect_overlays);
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
                let transform = parent.map_or(Affine::IDENTITY, |parent| {
                    let pod = self.pod(parent);
                    Affine::translate(pod.world_rect.origin().to_vec2())
                        * Affine::scale(pod.world_scale)
                });
                self.compute_world_rects(id, transform, false);
            }
        }
        roots.clear();
        self.placement_roots = roots;
    }
}
