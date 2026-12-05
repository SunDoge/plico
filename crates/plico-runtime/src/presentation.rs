//! Presentation geometry uses the same affine composition as scene painting.
use super::*;
use kurbo::{Point as KurboPoint, Rect as KurboRect};

pub(super) struct ParentClip {
    parent: NodeId,
    bounds: Option<[f32; 4]>,
}

pub(super) fn node_visual_bounds(node: &PlacedNode) -> [f32; 4] {
    if node.world_transform == kurbo::Affine::IDENTITY {
        return node.rect;
    }
    let [x0, y0, x1, y1] = node.rect.map(f64::from);
    let bounds = node
        .world_transform
        .transform_rect_bbox(KurboRect::new(x0, y0, x1, y1));
    [
        bounds.x0 as f32,
        bounds.y0 as f32,
        bounds.x1 as f32,
        bounds.y1 as f32,
    ]
}

fn node_layout_point(node: &PlacedNode, point: KurboPoint) -> Option<KurboPoint> {
    if node.world_opacity <= 0. {
        return None;
    }
    let transform = node.world_transform;
    let [a, b, c, d, tx, ty] = transform.as_coeffs();
    if [a, b, c, d] == [1., 0., 0., 1.] {
        return Some(KurboPoint::new(point.x - tx, point.y - ty));
    }
    if transform.determinant().abs() < 1e-12 {
        return None;
    }
    Some(transform.inverse() * point)
}

fn rect_contains(rect: [f32; 4], point: KurboPoint) -> bool {
    point.x >= f64::from(rect[0])
        && point.y >= f64::from(rect[1])
        && point.x < f64::from(rect[2])
        && point.y < f64::from(rect[3])
}

pub(super) fn node_clip_contains(node: &PlacedNode, point: KurboPoint) -> bool {
    node.own_clip
        .is_none_or(|clip| node_layout_point(node, point).is_some_and(|p| rect_contains(clip, p)))
}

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
    pub(super) fn update_presentation(&mut self, composed: bool, partial_scroll: bool) {
        #[cfg(feature = "profiling")]
        let _span = tracing::trace_span!(target: "plico::layout", "backend.presentation").entered();
        if self.geometry_dirty || self.stats.flatten_visits > 0 {
            if self.geometry_dirty && self.placed_indices_changed {
                self.hit.get_mut().invalidate_topology();
            } else if self.geometry_dirty
                || !partial_scroll
                || !composed
                || !self.presentation_roots.is_empty()
            {
                self.hit.get_mut().invalidate_bounds();
            }
            if !composed {
                for index in 0..self.placed.len() {
                    self.update_presentation_node(index);
                }
            }
            self.presentation_roots.clear();
        } else {
            self.update_presentation_roots();
        }
        self.presentation_dirty = false;
    }

    pub(super) fn update_presentation_roots(&mut self) {
        let mut dirty = std::mem::take(&mut self.presentation_roots);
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
        self.hit.get_mut().invalidate_subtree(start..index);
    }
    /// Presentation bounds in logical window coordinates; layout rect stays unchanged.
    pub fn visual_bounds(&self, id: NodeId) -> Option<[f32; 4]> {
        let node = self.placed.get(*self.placed_indices.get(&id)?)?;
        Some(node_visual_bounds(node))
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

    /// Reuse the last parent's clip while testing siblings in one query.
    pub(super) fn visible_bounds_with_parent_clip(
        &self,
        node: &PlacedNode,
        cache: &mut Option<ParentClip>,
    ) -> Option<[f32; 4]> {
        let Some(parent) = node
            .parent_node_id
            .filter(|_| node.own_clip.is_none() && self.shared_matches.flights.is_empty())
        else {
            return self.visible_bounds(node.node_id);
        };
        if node.world_opacity <= 0. {
            return None;
        }
        if cache.as_ref().is_none_or(|entry| entry.parent != parent) {
            let bounds = self.intersect_visual_clips(
                parent,
                [
                    f32::NEG_INFINITY,
                    f32::NEG_INFINITY,
                    f32::INFINITY,
                    f32::INFINITY,
                ],
                [0.; 4],
                None,
            );
            *cache = Some(ParentClip { parent, bounds });
        }
        let [left, top, right, bottom] = cache.as_ref()?.bounds?;
        let [x0, y0, x1, y1] = if node.world_transform == kurbo::Affine::IDENTITY {
            node.rect
        } else {
            node_visual_bounds(node)
        };
        if !(x0 < x1 && y0 < y1) {
            return None;
        }
        let bounds = [x0.max(left), y0.max(top), x1.min(right), y1.min(bottom)];
        (bounds[0] < bounds[2] && bounds[1] < bounds[3]).then_some(bounds)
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
        bounds: [f32; 4],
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
        self.intersect_visual_clips(id, bounds, margin, self.shared_flight(id))
    }

    fn intersect_visual_clips(
        &self,
        id: NodeId,
        mut bounds: [f32; 4],
        margin: [f32; 4],
        flight: Option<&plico_renderer::scene::PresentedFlight>,
    ) -> Option<[f32; 4]> {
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
        let node = self.placed.get(*self.placed_indices.get(&id)?)?;
        node_layout_point(node, KurboPoint::new(x, y))
    }
    pub(super) fn visual_contains(&self, id: NodeId, x: f64, y: f64) -> bool {
        let Some(node) = self.placed_indices.get(&id).map(|i| &self.placed[*i]) else {
            return false;
        };
        self.visual_contains_node(node, x, y)
    }

    pub(super) fn visual_contains_node(&self, node: &PlacedNode, x: f64, y: f64) -> bool {
        let point = KurboPoint::new(x, y);
        let Some(local) = node_layout_point(node, point) else {
            return false;
        };
        if !rect_contains(node.rect, local)
            || node
                .own_clip
                .is_some_and(|clip| !rect_contains(clip, local))
        {
            return false;
        }
        let flight = self.shared_flight(node.node_id);
        if flight.is_some_and(|flight| !rect_contains(flight.clip, point)) {
            return false;
        }
        let flight_root = flight.map(|flight| self.placed[flight.start].node_id);
        if flight_root == Some(node.node_id) {
            return true;
        }
        for ancestor in self.placed_chain_from(node.parent_node_id) {
            if !node_clip_contains(ancestor, point) {
                return false;
            }
            if flight_root == Some(ancestor.node_id) {
                break;
            }
        }
        true
    }
}
