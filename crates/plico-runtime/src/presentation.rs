//! Presentation geometry uses the same affine composition as scene painting.
use super::*;
use kurbo::{Point as KurboPoint, Rect as KurboRect};
impl Adapter {
    /// Iterate the placed ancestor chain starting at `start`, if it is placed.
    ///
    /// The walk ends at the root, or early at a zero-sized intermediate that
    /// the flattening walk omitted from `placed` while its (overflowing)
    /// children remain placed. Such an omitted node carries no effective clip
    /// — an empty clip would have culled its subtree — so every ancestor-chain
    /// invariant (clip folding, hit containment, scroll propagation, focus
    /// reveal) holds with the walk simply stopping there.
    fn placed_chain_from(&self, start: Option<NodeId>) -> impl Iterator<Item = &PlacedNode> + '_ {
        let mut current = start;
        std::iter::from_fn(move || {
            let id = current?;
            let node = self.placed.get(*self.placed_indices.get(&id)?)?;
            current = node.parent_node_id;
            Some(node)
        })
    }
    /// The placed chain of `id`, including `id` itself when placed.
    pub(super) fn placed_chain(&self, id: NodeId) -> impl Iterator<Item = &PlacedNode> + '_ {
        self.placed_chain_from(Some(id))
    }
    /// The placed ancestors of `id`, excluding `id` itself.
    pub(super) fn placed_ancestors(&self, id: NodeId) -> impl Iterator<Item = &PlacedNode> + '_ {
        let start = self
            .placed_indices
            .get(&id)
            .and_then(|&index| self.placed[index].parent_node_id);
        self.placed_chain_from(start)
    }
    pub(super) fn update_presentation(&mut self, composed: bool) {
        #[cfg(feature = "profiling")]
        let _span = tracing::trace_span!(target: "plico::layout", "backend.presentation").entered();
        if self.geometry_dirty || self.stats.flatten_visits > 0 {
            self.hit.get_mut().dirty = true;
            if !composed {
                for index in 0..self.placed.len() {
                    self.update_presentation_node(index);
                }
            }
            self.presentation_roots.clear();
        } else {
            let mut dirty = std::mem::take(&mut self.presentation_roots);
            if !dirty.is_empty() {
                self.hit.get_mut().dirty = true;
            }
            for &id in &dirty {
                let covered = self
                    .placed_ancestors(id)
                    .any(|node| dirty.contains(&node.node_id));
                if !covered {
                    self.update_presentation_subtree(id);
                }
            }
            dirty.clear();
            self.presentation_roots = dirty;
        }
        self.presentation_dirty = false;
    }
    pub(super) fn update_presentation_node(&mut self, index: usize) {
        let (parent, opacity) = self.placed[index]
            .parent_node_id
            .and_then(|id| self.placed_indices.get(&id))
            .map_or((kurbo::Affine::IDENTITY, 1.), |&parent| {
                let parent = &self.placed[parent];
                (parent.world_transform, parent.world_opacity)
            });
        let node = &mut self.placed[index];
        node.world_transform = plico_renderer::scene::resolve_node_transform(node, parent);
        node.world_opacity = opacity * node.paint.opacity;
        self.stats.presentation_visits += 1;
    }
    pub(super) fn update_presentation_subtree(&mut self, id: NodeId) {
        let Some(&start) = self.placed_indices.get(&id) else {
            return;
        };
        let depth = self.placed[start].depth;
        self.update_presentation_node(start);
        let mut index = start + 1;
        while index < self.placed.len() && self.placed[index].depth > depth {
            self.update_presentation_node(index);
            index += 1;
        }
    }
    /// Presentation bounds in logical window coordinates; layout rect stays unchanged.
    pub fn visual_bounds(&self, id: NodeId) -> Option<[f32; 4]> {
        let node = self.placed.get(*self.placed_indices.get(&id)?)?;
        let r = node.rect.map(f64::from);
        let r = node
            .world_transform
            .transform_rect_bbox(KurboRect::new(r[0], r[1], r[2], r[3]));
        Some([r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32])
    }
    pub(super) fn shared_flight(
        &self,
        id: NodeId,
    ) -> Option<&plico_renderer::scene::PresentedFlight> {
        if self.shared_matches.flights.is_empty() {
            return None;
        }
        let index = *self.placed_indices.get(&id)?;
        self.shared_matches
            .flights
            .iter()
            .rev()
            .find(|flight| (flight.start..flight.end).contains(&index))
    }

    pub(super) fn visible_bounds(&self, id: NodeId) -> Option<[f32; 4]> {
        self.clipped_visual_bounds(id, self.visual_bounds(id)?, [0.; 4])
    }

    pub(super) fn visible_fraction(&self, id: NodeId, size: [f32; 2], margin: [f32; 4]) -> f64 {
        let Some(whole) = self.visual_bounds(id) else {
            return 0.;
        };
        let [top, right, bottom, left] = margin;
        let bounds = [
            whole[0].max(-left),
            whole[1].max(-top),
            whole[2].min(size[0] + right),
            whole[3].min(size[1] + bottom),
        ];
        let Some(visible) = self.clipped_visual_bounds(id, bounds, margin) else {
            return 0.;
        };
        let area =
            |r: [f32; 4]| (f64::from(r[2]) - f64::from(r[0])) * (f64::from(r[3]) - f64::from(r[1]));
        area(visible) / area(whole)
    }

    fn clipped_visual_bounds(
        &self,
        id: NodeId,
        mut bounds: [f32; 4],
        margin: [f32; 4],
    ) -> Option<[f32; 4]> {
        if self
            .placed
            .get(*self.placed_indices.get(&id)?)?
            .world_opacity
            <= 0.
        {
            return None;
        }
        let flight = self.shared_flight(id);
        for node in self.placed_chain(id) {
            if let Some(clip) = node.own_clip {
                // Axis-only clips have infinite edges. A matrix multiply with
                // a zero cross-axis coefficient would turn them into NaN.
                let mut c = self.visual_rect(
                    node.node_id,
                    clip.map(|v| f64::from(v.clamp(f32::MIN, f32::MAX))),
                )?;
                if node.node_id != id && node.scroll.scrollable.iter().any(|&v| v) {
                    let [top, right, bottom, left] = margin.map(f64::from);
                    c = [c[0] - left, c[1] - top, c[2] + right, c[3] + bottom];
                }
                bounds = [
                    bounds[0].max(c[0] as f32),
                    bounds[1].max(c[1] as f32),
                    bounds[2].min(c[2] as f32),
                    bounds[3].min(c[3] as f32),
                ];
            }
            if flight.is_some_and(|flight| self.placed[flight.start].node_id == node.node_id) {
                break;
            }
        }
        if let Some(flight) = flight {
            let [left, top, right, bottom] = flight.clip;
            bounds = [
                bounds[0].max(left),
                bounds[1].max(top),
                bounds[2].min(right),
                bounds[3].min(bottom),
            ];
        }
        (bounds[0] < bounds[2] && bounds[1] < bounds[3]).then_some(bounds)
    }
    pub(super) fn visual_rect(&self, id: NodeId, rect: [f64; 4]) -> Option<[f64; 4]> {
        let r = self
            .placed
            .get(*self.placed_indices.get(&id)?)?
            .world_transform
            .transform_rect_bbox(KurboRect::new(rect[0], rect[1], rect[2], rect[3]));
        Some([r.x0, r.y0, r.x1, r.y1])
    }
    pub(super) fn layout_point(&self, id: NodeId, x: f64, y: f64) -> Option<KurboPoint> {
        let p = self.placed.get(*self.placed_indices.get(&id)?)?;
        if p.world_opacity <= 0. || p.world_transform.determinant().abs() < 1e-12 {
            return None;
        }
        Some(p.world_transform.inverse() * KurboPoint::new(x, y))
    }
    pub(super) fn visual_contains(&self, id: NodeId, x: f64, y: f64) -> bool {
        let Some(node) = self.placed_indices.get(&id).map(|i| &self.placed[*i]) else {
            return false;
        };
        let inside = |r: [f32; 4], point: KurboPoint| {
            point.x >= r[0] as f64
                && point.y >= r[1] as f64
                && point.x < r[2] as f64
                && point.y < r[3] as f64
        };
        if !self
            .layout_point(id, x, y)
            .is_some_and(|p| inside(node.rect, p))
        {
            return false;
        }
        let flight = self.shared_flight(id);
        if flight.is_some_and(|flight| !inside(flight.clip, KurboPoint::new(x, y))) {
            return false;
        }
        for ancestor in self.placed_chain(id) {
            if ancestor.own_clip.is_some_and(|clip| {
                !self
                    .layout_point(ancestor.node_id, x, y)
                    .is_some_and(|p| inside(clip, p))
            }) {
                return false;
            }
            if flight.is_some_and(|flight| self.placed[flight.start].node_id == ancestor.node_id) {
                break;
            }
        }
        true
    }
}
