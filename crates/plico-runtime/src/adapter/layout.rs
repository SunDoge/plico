//! Layout cache maintenance and control geometry alignment.
use super::*;

#[cfg(test)]
mod align_tests;
#[cfg(test)]
mod disjoint_scroll_tests;
#[cfg(test)]
mod inline_tests;
#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod nested_scroll_tests;
#[cfg(test)]
mod sticky_tests;

#[derive(Default)]
pub(crate) struct ScrollOffsets {
    offsets: HashMap<NodeId, [f32; 2]>,
    changed: HashSet<NodeId>,
}

impl std::ops::Deref for ScrollOffsets {
    type Target = HashMap<NodeId, [f32; 2]>;

    fn deref(&self) -> &Self::Target {
        &self.offsets
    }
}

impl ScrollOffsets {
    pub(crate) fn set(&mut self, id: NodeId, next: [f32; 2]) {
        let offset = self.offsets.entry(id).or_default();
        if *offset != next {
            *offset = next;
            self.changed.insert(id);
        }
    }

    pub(crate) fn set_axis(&mut self, id: NodeId, axis: usize, value: f32) -> bool {
        let offset = &mut self.offsets.entry(id).or_default()[axis];
        let changed = *offset != value;
        if changed {
            *offset = value;
            self.changed.insert(id);
        }
        changed
    }

    pub(super) fn remove(&mut self, id: &NodeId) {
        self.offsets.remove(id);
        self.changed.remove(id);
    }

    pub(super) fn clear_changes(&mut self) {
        self.changed.clear();
    }
}

#[derive(PartialEq, Eq)]
pub(super) enum GeometryPatch {
    StableSlots,
    Subtrees,
    FullProjection,
}

impl Adapter {
    pub(super) fn layout_changed(&mut self, entity: Entity) -> bool {
        self.stats.layout_cache_checks += 1;
        let Some(retained) = self.nodes.get(&entity) else {
            return true;
        };
        retained.layout.as_ref() != self.tree.layout(retained.id).ok()
    }

    pub(super) fn collect_changed_layouts(
        &mut self,
        engine: &Engine,
        entity: Entity,
        candidates: &mut HashSet<Entity>,
    ) {
        if self.layout_changed(entity) {
            candidates.insert(entity);
            return;
        }
        // A fixed-size parent can keep its own box while gap, alignment or
        // distribution changes move its children. Check the whole dirty
        // subtree instead of treating the unchanged parent as clean.
        if let Some(node) = engine.node(entity) {
            for &child in node.children {
                self.collect_changed_layouts(engine, child, candidates);
            }
        }
    }

    pub(super) fn cache_layout_subtree(&mut self, id: NodeId) {
        let mut pending = std::mem::take(&mut self.layout_cache_scratch);
        pending.clear();
        pending.push(id);
        while let Some(id) = pending.pop() {
            let layout = self.tree.layout(id).ok().copied();
            let Some(entity) = self.reverse.get(&id) else {
                continue;
            };
            let Some(retained) = self.nodes.get_mut(entity) else {
                continue;
            };
            retained.layout = layout;
            pending.extend(retained.children.iter().copied());
        }
        self.layout_cache_scratch = pending;
    }

    pub(super) fn cache_all_layouts(&mut self) {
        let tree = &self.tree;
        for retained in self.nodes.values_mut() {
            retained.layout = tree.layout(retained.id).ok().copied();
        }
    }

    pub(super) fn patch_placed_paint(&mut self) {
        for id in &self.paint_dirty {
            if let Some(&index) = self.placed_indices.get(id) {
                self.placed[index]
                    .paint
                    .clone_from(self.tree.get_node_context(*id).unwrap());
                self.stats.paint_patches += 1;
            }
        }
    }

    /// Patch only layout-affected subtrees. The ancestor/sibling checks are
    /// necessary because Taffy's clean cache does not mean that a child's new
    /// intrinsic size left its parent's other children in the same position.
    pub(super) fn patch_dirty_geometry(&mut self, engine: &Engine) -> Option<GeometryPatch> {
        // A shifted top-sticky subtree is already in projected coordinates.
        // A fresh flatten recomputes its constraint after sibling layouts move.
        if !self.shifted_vertical_sticky.is_empty() {
            return None;
        }
        let mut candidates = HashSet::new();
        for &root in &self.topology_roots {
            if !self.nodes.contains_key(&root) {
                return None;
            }
            // Child insertion, removal and reordering change the preorder even
            // when every surviving Taffy box keeps its old layout.
            candidates.insert(root);
        }
        let dirty_roots: Vec<_> = self.geometry_roots.iter().copied().collect();
        let shared_ancestors = dirty_roots.len() > 1;
        let mut checked_parents = HashSet::new();
        for root in dirty_roots {
            self.collect_changed_layouts(engine, root, &mut candidates);
            let mut cursor = Some(root);
            while let Some(entity) = cursor {
                if !self.nodes.contains_key(&entity) {
                    return None;
                }
                if self.layout_changed(entity) {
                    candidates.insert(entity);
                }
                let Some(parent) = engine.parent(entity) else {
                    break;
                };
                // A previous root already checked this sibling group and
                // continued up the same ancestor chain. Its dirty subtree
                // was checked separately, as was this root's subtree above.
                if shared_ancestors && !checked_parents.insert(parent) {
                    break;
                }
                if let Some(parent_node) = engine.node(parent) {
                    for &sibling in parent_node.children {
                        if self.layout_changed(sibling) {
                            candidates.insert(sibling);
                        }
                    }
                }
                cursor = Some(parent);
            }
        }

        // A changed ancestor already covers its descendants. Also promote a
        // previously unplaced (zero-size) node to its nearest placed ancestor,
        // which supplies a valid preorder range and inherited clip.
        let mut roots = Vec::new();
        for &entity in &candidates {
            let mut ancestor = engine.parent(entity);
            let mut covered = false;
            while let Some(parent) = ancestor {
                if candidates.contains(&parent) {
                    covered = true;
                    break;
                }
                ancestor = engine.parent(parent);
            }
            if covered {
                continue;
            }
            let mut cursor = Some(entity);
            let placed = loop {
                let current = cursor?;
                let retained = self.nodes.get(&current)?;
                if self.placed_indices.contains_key(&retained.id) {
                    break retained.id;
                }
                cursor = engine.parent(current);
            };
            roots.push(placed);
        }
        roots.sort_by_key(|id| self.placed_indices[id]);
        roots.dedup();

        let mut patches = Vec::new();
        let mut covered_end = 0;
        for id in roots {
            let start = self.placed_indices[&id];
            if start < covered_end {
                continue;
            }
            let depth = self.placed[start].depth;
            let end = self.placed[start + 1..]
                .iter()
                .position(|node| node.depth <= depth)
                .map_or(self.placed.len(), |offset| start + 1 + offset);
            covered_end = end;
            patches.push((start, end, id));
        }
        let structural =
            self.stats.created > 0 || self.stats.removed > 0 || self.stats.child_writes > 0;
        let covered: usize = patches.iter().map(|(start, end, _)| end - start).sum();
        if structural
            && self.placed.len() >= 32
            && (patches.len() > 1 || covered * 2 >= self.placed.len())
        {
            // Several structural ranges, or one range covering most of the
            // window, make a fresh preorder cheaper than checks and splices.
            // The candidate set is still exact enough for local Scene reuse.
            for entity in candidates.iter().chain(&self.geometry_roots) {
                if let Some(retained) = self.nodes.get(entity) {
                    self.scene_dirty_nodes.insert(retained.id);
                }
            }
            return Some(GeometryPatch::FullProjection);
        }
        let mut stable_slots = true;
        for (start, end, id) in patches.into_iter().rev() {
            let entity = self.reverse.get(&id).copied()?;
            let previous_layout = self.nodes[&entity].layout?;
            let ancestors = std::iter::successors(self.placed[start].parent_node_id, |id| {
                self.placed_indices
                    .get(id)
                    .and_then(|&index| self.placed[index].parent_node_id)
            })
            .map_while(|id| {
                self.placed_indices
                    .get(&id)
                    .map(|&index| &self.placed[index])
            });
            let mut replacement = flatten_subtree_with_scroll(
                &self.tree,
                &self.placed[start],
                &previous_layout,
                ancestors,
                &self.scroll_offsets,
            );
            if replacement
                .iter()
                .chain(&self.placed[start..end])
                .any(|node| node.paint.sticky_insets.vertical())
            {
                return None;
            }
            let same_slots = replacement.len() == end - start
                && replacement
                    .iter()
                    .zip(&self.placed[start..end])
                    .all(|(new, old)| {
                        new.node_id == old.node_id
                            && new.depth == old.depth
                            && new.parent_node_id == old.parent_node_id
                            && new.content_size[0] == old.content_size[0]
                            && new.scroll.scrollable == old.scroll.scrollable
                    });
            if same_slots {
                for (new, old) in replacement.iter_mut().zip(&self.placed[start..end]) {
                    new.scroll.opacity = old.scroll.opacity;
                    new.scroll.interaction = old.scroll.interaction;
                }
                self.presentation_roots.insert(id);
            }
            stable_slots &= same_slots;
            self.stats.flatten_visits += replacement.len();
            self.stats.flatten_patches += 1;
            self.placed.splice(start..end, replacement);
            self.cache_layout_subtree(id);
            self.scene_dirty_nodes.insert(id);
        }
        for entity in &self.geometry_roots {
            if let Some(retained) = self.nodes.get(entity) {
                self.scene_dirty_nodes.insert(retained.id);
            }
        }
        Some(if stable_slots {
            GeometryPatch::StableSlots
        } else {
            GeometryPatch::Subtrees
        })
    }

    pub(crate) fn can_patch_popup_portals(&self) -> bool {
        self.scroll_elastic.is_none() && self.shifted_vertical_sticky.is_empty()
    }

    /// Project viewport portals after layout changed only their absolute
    /// descendants. The caller has already resolved the surrounding geometry.
    pub(crate) fn patch_popup_portals(
        &mut self,
        root: NodeId,
        portals: &[(NodeId, taffy::Layout)],
    ) -> Option<()> {
        if !self.can_patch_popup_portals() {
            return None;
        }
        let parent = &self.placed[*self.placed_indices.get(&root)?];
        let mut patches = Vec::with_capacity(portals.len());
        let mut stable_slots = !self.geometry_dirty && !self.align_indices_dirty;
        for &(id, previous_layout) in portals {
            let start = *self.placed_indices.get(&id)?;
            let previous = &self.placed[start];
            if previous.parent_node_id != Some(root) {
                return None;
            }
            let end = self.placed[start + 1..]
                .iter()
                .position(|node| node.depth <= previous.depth)
                .map_or(self.placed.len(), |offset| start + 1 + offset);
            let mut replacement = flatten_subtree_with_scroll(
                &self.tree,
                previous,
                &previous_layout,
                std::iter::once(parent),
                &self.scroll_offsets,
            );
            if replacement
                .iter()
                .chain(&self.placed[start..end])
                .any(|node| node.paint.sticky_insets.vertical())
            {
                return None;
            }
            let previous = &self.placed[start..end];
            stable_slots &= replacement.len() == previous.len()
                && replacement.iter().zip(previous).all(|(new, old)| {
                    new.node_id == old.node_id
                        && new.depth == old.depth
                        && new.parent_node_id == old.parent_node_id
                        && new.scroll.scrollable == old.scroll.scrollable
                });
            if stable_slots {
                for (new, old) in replacement.iter_mut().zip(previous) {
                    new.scroll.opacity = old.scroll.opacity;
                    new.scroll.interaction = old.scroll.interaction;
                }
            }
            patches.push((start, end, replacement));
        }
        patches.sort_unstable_by_key(|(start, _, _)| *start);
        for (start, end, replacement) in patches.into_iter().rev() {
            self.stats.flatten_visits += replacement.len();
            self.placed.splice(start..end, replacement);
        }
        if !stable_slots {
            self.reindex_placed();
        }
        for &(id, _) in portals {
            self.scene_dirty_nodes.insert(id);
            self.update_presentation_subtree(id);
        }
        self.update_presentation(true, stable_slots);
        Some(())
    }

    /// Exclude a table row's frozen strip from the useful part of its
    /// horizontal port. A target in the strip does not need to scroll.
    pub(crate) fn inline_reveal_port(
        &self,
        engine: &Engine,
        target: NodeId,
        ancestors: &[NodeId],
        port: [f32; 4],
    ) -> Option<[f32; 2]> {
        let [left, _, right, _] = port;
        // An inner horizontal port owns the sticky descendants it contains.
        let nested = ancestors.iter().rposition(|id| {
            self.placed_indices
                .get(id)
                .is_some_and(|&index| self.placed[index].scroll.scrollable[0])
        });
        let (mut child, ancestors) = nested.map_or((target, ancestors), |inner| {
            (ancestors[inner], &ancestors[inner + 1..])
        });
        for &id in ancestors {
            let pinned = self
                .tree
                .get_node_context(child)
                .is_some_and(|paint| paint.sticky_insets.horizontal());
            if pinned {
                return None;
            }
            if self
                .reverse
                .get(&id)
                .and_then(|&entity| engine.node(entity))
                .is_some_and(|node| {
                    matches!(
                        node.style.role,
                        Some(plico::WidgetRole::TableRow | plico::WidgetRole::TreeItem)
                    )
                })
            {
                let mut leading = 0_f32;
                let mut trailing = 0_f32;
                for cell in self.tree.child_ids(id) {
                    let Some(paint) = self.tree.get_node_context(cell) else {
                        continue;
                    };
                    if !paint.sticky_insets.horizontal() {
                        continue;
                    }
                    let Ok(layout) = self.tree.layout(cell) else {
                        continue;
                    };
                    let [start, end] = paint.sticky_insets.resolve_horizontal(right - left);
                    if let Some(inset) = start {
                        leading = leading.max(inset + layout.size.width);
                    }
                    if let Some(inset) = end {
                        trailing = trailing.max(inset + layout.size.width);
                    }
                }
                let rtl = self
                    .tree
                    .style(id)
                    .is_ok_and(|style| style.direction == taffy::Direction::Rtl);
                let bounds = if rtl {
                    [left + trailing, right - leading]
                } else {
                    [left + leading, right - trailing]
                };
                return (bounds[0] < bounds[1]).then_some(bounds);
            }
            child = id;
        }
        Some([left, right])
    }

    /// Preserve distance from the right edge as RTL content or its port resizes.
    pub(super) fn rebase_rtl_scroll(&mut self) {
        for &index in &self.scroll_indices {
            let node = &self.placed[index];
            if !node.scroll.scrollable[0] {
                continue;
            }
            let id = node.node_id;
            // The previous placed snapshot can still contain scrollports removed
            // by this declaration (such as a horizontal bar after an edit).
            if !self.reverse.contains_key(&id) {
                continue;
            }
            let rtl = self.tree.style(id).is_ok_and(|style| {
                style.direction == taffy::Direction::Rtl
                    && style.overflow.x == taffy::Overflow::Scroll
            });
            if !rtl {
                continue;
            }
            let Ok(layout) = self.tree.layout(id) else {
                continue;
            };
            let range = layout.scroll_width();
            let change = range - node.scroll.range[0];
            if change != 0. {
                let mut offset = self
                    .scroll_offsets
                    .get(&id)
                    .copied()
                    .unwrap_or(node.scroll.offset);
                offset[0] = (offset[0] + change).clamp(0., range);
                self.scroll_offsets.set(id, offset);
                self.scroll_motions.remove(&(id, 0));
                self.scroll_dirty = true;
            }
        }
    }

    /// Project independent changed branches atomically, with outer ports
    /// covering changes to their nested ports.
    pub(super) fn project_changed_scrollports(&mut self) -> Vec<std::ops::Range<usize>> {
        if self.stats.created != 0
            || self.stats.removed != 0
            || self.stats.child_writes != 0
            || self.placed_indices_changed
            || self.presentation_dirty
            || !self.popup_placements.is_empty()
            || !self.popup_motions.is_empty()
            || self.scroll_elastic.is_some()
            || self.placed.len() != self.nodes.len()
        {
            return Vec::new();
        }
        let mut indices = Vec::new();
        for (index, offset) in self.changed_placed_scrollports() {
            let scroll = self.placed[index].scroll;
            if (0..2).any(|axis| offset[axis] != scroll.offset[axis] && !scroll.scrollable[axis]) {
                return Vec::new();
            }
            indices.push(index);
        }
        indices.sort_unstable();
        let mut candidates = Vec::new();
        let mut remaining = self.placed.len() / 2;
        let mut indices = indices.into_iter().peekable();
        while let Some(start) = indices.next() {
            if candidates.len() == hit::MAX_LOCAL_HIT_PATCHES {
                return Vec::new();
            }
            let Some((range, replacement)) = self.prepare_scroll_patch(start, remaining) else {
                return Vec::new();
            };
            remaining -= range.len();
            while indices.next_if(|index| *index < range.end).is_some() {}
            candidates.push((range, replacement));
        }
        // A paint change in a projected branch or on an enclosing node can
        // affect its inherited clip, stacking, or control geometry. Only
        // project when the independently patched paint is in other branches.
        if self.paint_dirty.iter().any(|id| {
            self.placed_indices.get(id).is_none_or(|&index| {
                let previous = &self.placed[index];
                let paint = self.tree.get_node_context(*id).unwrap();
                previous.paint.overlay_plane != paint.overlay_plane
                    || previous.own_clip.is_some()
                        && previous.paint.border_radii != paint.border_radii
                    || candidates.iter().any(|(range, _)| {
                        range.contains(&index)
                            || self
                                .placed_ancestors(self.placed[range.start].node_id)
                                .any(|ancestor| ancestor.node_id == *id)
                    })
            })
        }) {
            return Vec::new();
        }
        candidates
            .into_iter()
            .map(|(range, replacement)| {
                self.stats.flatten_patches += 1;
                self.stats.flatten_visits += replacement.len();
                for (slot, mut node) in self.placed[range.clone()].iter_mut().zip(replacement) {
                    if self
                        .scrollbar_drag
                        .is_some_and(|(dragged, ..)| dragged == node.node_id)
                    {
                        node.scroll.interaction = 2;
                    }
                    *slot = node;
                }
                self.apply_sticky(false, Some(range.clone()));
                self.update_presentation_subtree(self.placed[range.start].node_id);
                range
            })
            .collect()
    }

    fn prepare_scroll_patch(
        &self,
        start: usize,
        limit: usize,
    ) -> Option<(std::ops::Range<usize>, Vec<PlacedNode>)> {
        let port = self.placed.get(start)?;
        let parent = port.parent_node_id?;
        // A sticky root or ancestor can already carry a sticky displacement.
        // Its inherited clip and natural origin require a full placement.
        let sticky_ancestor = !self.vertical_sticky_indices.is_empty()
            && self
                .placed_ancestors(port.node_id)
                .any(|ancestor| ancestor.paint.sticky_insets.vertical());
        if port.paint.sticky_insets.horizontal()
            || port.paint.sticky_insets.vertical()
            || sticky_ancestor
            || (start == 1 && self.tree.child_count(parent) == 1)
        {
            return None;
        }
        let end = start
            + 1
            + self.placed[start + 1..]
                .iter()
                .take(limit)
                .take_while(|node| node.depth > port.depth)
                .count();
        if end - start > limit {
            return None;
        }
        let id = port.node_id;
        let layout = self.tree.layout(id).ok()?;
        let replacement = flatten_subtree_with_scroll(
            &self.tree,
            port,
            layout,
            self.placed_ancestors(id),
            &self.scroll_offsets,
        );
        if replacement.len() != end - start
            || replacement
                .first()
                .is_none_or(|node| node.rect != port.rect)
            || replacement
                .iter()
                .zip(&self.placed[start..end])
                .any(|(new, old)| {
                    // Editors publish their scroll axes after Taffy placement.
                    let container_axes_changed = new.scroll.scrollable != old.scroll.scrollable
                        && !(new.scroll.scrollable == [false; 2]
                            && self
                                .reverse
                                .get(&new.node_id)
                                .is_some_and(|entity| self.input_align_nodes.contains(entity)));
                    // A horizontal port rebuilds the inline reference box
                    // for all of its descendants, including sticky cells.
                    new.node_id != old.node_id
                        || new.depth != old.depth
                        || new.parent_node_id != old.parent_node_id
                        || container_axes_changed
                        || (!port.scroll.scrollable[0] && new.paint.sticky_insets.horizontal())
                })
        {
            return None;
        }
        Some((start..end, replacement))
    }

    pub(super) fn reconcile_scroll_offsets(&mut self, patches: &[std::ops::Range<usize>]) -> bool {
        let mut clamped = false;
        if !patches.is_empty() {
            for patch in patches {
                // Local projection verified the placed slots and scroll axes are unchanged.
                let start = self
                    .scroll_indices
                    .partition_point(|index| *index < patch.start);
                let end = self
                    .scroll_indices
                    .partition_point(|index| *index < patch.end);
                clamped |= self.reconcile_scroll_slots(start..end);
            }
        } else {
            // An omitted node keeps its offset until it is placed again. When
            // a visible port becomes a plain container, drop its old offset
            // and re-flatten if its children still carry that translation.
            self.scroll_offsets.offsets.retain(|id, _| {
                let Some(&index) = self.placed_indices.get(id) else {
                    return true;
                };
                let node = &self.placed[index];
                if !node.scroll.scrollable.contains(&true) {
                    clamped |= node.scroll.offset != [0., 0.];
                    return false;
                }
                true
            });
            clamped |= self.reconcile_scroll_slots(0..self.scroll_indices.len());
        }
        clamped
    }

    fn reconcile_scroll_slots(&mut self, slots: std::ops::Range<usize>) -> bool {
        let mut clamped = false;
        for &index in &self.scroll_indices[slots] {
            let p = &self.placed[index];
            let offset = std::array::from_fn(|axis| {
                let key = (p.node_id, axis);
                if self
                    .scroll_motions
                    .get(&key)
                    .is_some_and(|m| m.target > p.scroll.range[axis])
                    && !matches!(
                        self.scroll_snap_rest.get(&key),
                        Some(Some(
                            crate::scroll_snap::SnapMarker::Row(_)
                                | crate::scroll_snap::SnapMarker::VirtualEnd
                        ))
                    )
                {
                    self.scroll_motions.remove(&key);
                }
                if p.scroll.scrollable[axis] {
                    p.scroll.offset[axis].clamp(0., p.scroll.range[axis])
                } else {
                    0.
                }
            });
            clamped |= offset != p.scroll.offset;
            self.scroll_offsets.offsets.insert(p.node_id, offset);
        }
        clamped
    }

    pub(super) fn changed_placed_scrollports(&self) -> impl Iterator<Item = (usize, [f32; 2])> {
        self.scroll_offsets.changed.iter().filter_map(|id| {
            let index = *self.placed_indices.get(id)?;
            let offset = self.scroll_offsets[id];
            (self.placed[index].scroll.offset != offset).then_some((index, offset))
        })
    }

    pub(crate) fn rebuild_placed(&mut self, root: NodeId) -> bool {
        let elastic = self
            .scroll_elastic
            .as_ref()
            .and_then(scroll_motion::ScrollElastic::projection);
        let pure_scroll = self.scroll_dirty
            && !self.geometry_dirty
            && self.stats.sync_visits == 0
            && self.stats.removed == 0
            && self.paint_dirty.is_empty()
            && self.popup_placements.is_empty()
            && self.popup_motions.is_empty();
        let same_index = pure_scroll
            && plico_renderer::layout::try_project_retained_scroll_into(
                &self.tree,
                root,
                &self.scroll_offsets,
                elastic,
                &mut self.placed,
            )
            || project_scroll_into(
                &self.tree,
                root,
                &self.scroll_offsets,
                elastic,
                &mut self.placed,
            );
        self.stats.flatten_visits += self.placed.len();
        if same_index
            && !self.geometry_dirty
            && self.stats.sync_visits == 0
            && self.stats.removed == 0
        {
            // Geometry still changed for hit testing. Membership in the
            // placed, scroll and control-alignment indices only changes on
            // slot replacement or sync, which this projection ruled out.
            self.hit.get_mut().invalidate_bounds();
            if let Some((dragged, ..)) = self.scrollbar_drag
                && let Some(&index) = self.placed_indices.get(&dragged)
            {
                self.placed[index].scroll.interaction = 2;
            }
        } else {
            self.reindex_placed();
        }
        // With every parent placed, flatten's composed transforms exactly
        // match the runtime parent chain. Only shifted sticky subtrees need
        // their composed transforms refreshed.
        let composed = self.placed.len() == self.nodes.len();
        self.apply_sticky(composed, None);
        composed
    }

    pub(crate) fn reindex_placed(&mut self) {
        #[cfg(feature = "profiling")]
        let _span = tracing::trace_span!(target: "plico::layout", "backend.index").entered();
        self.hit.get_mut().invalidate_topology();
        self.placed_indices_changed = true;
        self.align_indices_dirty = false;
        self.placed_indices.clear();
        self.scroll_indices.clear();
        self.vertical_sticky_indices.clear();
        self.control_align_indices.clear();
        self.input_align_indices.clear();
        for (index, node) in self.placed.iter_mut().enumerate() {
            self.placed_indices.insert(node.node_id, index);
            if node.paint.sticky_insets.vertical() {
                self.vertical_sticky_indices.push(index);
            }
            // Reset all scroll projections while already rebuilding this index.
            // Later paint-only updates need to visit actual scroll ports only.
            node.scroll.opacity = 0.;
            node.scroll.interaction = if self
                .scrollbar_drag
                .is_some_and(|(id, ..)| id == node.node_id)
            {
                2
            } else {
                0
            };
            if node.scroll.scrollable.contains(&true)
                && !self
                    .reverse
                    .get(&node.node_id)
                    .is_some_and(|entity| self.input_align_nodes.contains(entity))
            {
                self.scroll_indices.push(index);
            }
        }
        self.scrollbars.retain(|id| {
            self.placed_indices.get(id).is_some_and(|&index| {
                self.placed[index].scroll.scrollable.contains(&true)
                    || self
                        .reverse
                        .get(id)
                        .is_some_and(|entity| self.input_align_nodes.contains(entity))
            })
        });
        // Membership is maintained by targeted sync. Do not fetch the large
        // retained record for every placed label/container just to classify it.
        for (members, indices) in [
            (&self.control_align_nodes, &mut self.control_align_indices),
            (&self.input_align_nodes, &mut self.input_align_indices),
        ] {
            for entity in members {
                if let Some(index) = self.placed_indices.get(&self.nodes[entity].id) {
                    indices.push(*index);
                }
            }
        }
        self.control_align_indices.sort_unstable();
        self.input_align_indices.sort_unstable();
    }
    pub(super) fn align_controls(
        &mut self,
        tcx: &mut TextContext,
        engine: &Engine,
        scroll_projection: Option<&[std::ops::Range<usize>]>,
    ) -> bool {
        let epoch = tcx.cache_generation();
        if let Some(ranges) = scroll_projection {
            // Projected slots start at their raw origins. Other controls
            // retain the aligned origin from the previous frame.
            for range in ranges {
                let start = self
                    .control_align_indices
                    .partition_point(|index| *index < range.start);
                let end = self
                    .control_align_indices
                    .partition_point(|index| *index < range.end);
                for slot in start..end {
                    let index = self.control_align_indices[slot];
                    if !self.align_projected_control(index, epoch) {
                        self.align_control_text(index, tcx);
                    }
                }
            }
            for dirty in 0..self.paint_dirty.len() {
                if let Some(&index) = self.placed_indices.get(&self.paint_dirty[dirty])
                    && !ranges.iter().any(|range| range.contains(&index))
                {
                    self.align_control_text(index, tcx);
                }
            }
        } else {
            for slot in 0..self.control_align_indices.len() {
                self.align_control_text(self.control_align_indices[slot], tcx);
            }
        }
        let mut input_aligned_outside_projection = false;
        for slot in 0..self.input_align_indices.len() {
            let index = self.input_align_indices[slot];
            let projected = scroll_projection
                .is_some_and(|ranges| ranges.iter().any(|range| range.contains(&index)));
            if scroll_projection.is_none()
                || (!projected && self.placed_indices_changed)
                || !self.reuse_scroll_input(index, epoch, engine, projected)
            {
                input_aligned_outside_projection |= scroll_projection.is_some() && !projected;
                self.align_input(index, tcx, engine);
            }
        }
        input_aligned_outside_projection
    }

    fn align_projected_control(&mut self, index: usize, epoch: usize) -> bool {
        let node = &mut self.placed[index];
        let Some(cached) = self.control_metrics.get(&node.node_id).filter(|cached| {
            cached.epoch == epoch
                && cached.width == node.content_size[0]
                && (cached.center_horizontal || node.paint.widget.is_some())
        }) else {
            return false;
        };
        // A pure scroll projection just rewrote the unaligned origin from
        // the layout box. Apply the cached alignment once to that origin.
        if let Some([width, height, _]) = cached.metrics {
            node.content_origin[1] += (node.content_size[1] - height).max(0.) / 2.;
            if cached.center_horizontal {
                node.content_origin[0] += (node.content_size[0] - width).max(0.) / 2.;
            }
        }
        self.stats.control_align_checks += 1;
        self.stats.control_metric_reuses += 1;
        true
    }
    /// Center the shaped text block in leaf controls. Indicators then follow its
    /// first line, so wrapped labels do not drag the marker to the paragraph center.
    pub(super) fn align_control_text(&mut self, index: usize, tcx: &mut TextContext) {
        self.stats.control_align_checks += 1;
        let placed = &mut self.placed[index];
        let Some(&entity) = self.reverse.get(&placed.node_id) else {
            return;
        };
        let retained = self.nodes.get_mut(&entity).unwrap();
        let PaintKey {
            style,
            kind,
            theme,
            checked_progress: progress,
            hovered,
            ..
        } = retained.paint_key;
        if !super::aligns_control_text(kind, &style) {
            return;
        }
        let epoch = tcx.cache_generation();
        let metrics = if let Some(cached) = self.control_metrics.get(&placed.node_id)
            && cached.epoch == epoch
            && cached.width == placed.content_size[0]
        {
            self.stats.control_metric_reuses += 1;
            cached.metrics
        } else {
            self.stats.control_metric_builds += 1;
            let metrics = plico_renderer::scene::layout_node_paragraph(tcx, placed).map(|layout| {
                let metrics = layout.metrics();
                [metrics.width, metrics.height, metrics.first_line_height]
            });
            self.control_metrics.insert(
                placed.node_id,
                ControlMetrics {
                    epoch,
                    width: placed.content_size[0],
                    center_horizontal: kind == Kind::Button,
                    metrics,
                },
            );
            metrics
        };
        if let Some([text_width, text_height, _]) = metrics {
            let geometry = self.tree.layout(placed.node_id).unwrap();
            // Rebuild from the box every time: paint-only animation frames reuse
            // placed nodes, and adding an offset would accumulate vertical drift.
            placed.content_origin[1] = placed.rect[1]
                + geometry.border.top
                + geometry.padding.top
                + (placed.content_size[1] - text_height).max(0.) / 2.;
            if kind == Kind::Button {
                placed.content_origin[0] = placed.rect[0]
                    + geometry.border.left
                    + geometry.padding.left
                    + (placed.content_size[0] - text_width).max(0.) / 2.;
            }
        }
        if kind == Kind::Button {
            return;
        }
        let line_height = metrics
            .map(|metrics| metrics[2])
            .unwrap_or(placed.content_size[1]);
        let label_fits = placed.paint.text.is_none()
            || metrics.is_some_and(|[width, height, _]| {
                width <= placed.content_size[0] + 1. && height <= placed.content_size[1] + 1.
            });
        let geometry = (line_height, label_fits);
        if placed.paint.widget.is_some() && retained.toggle_geometry == Some(geometry) {
            return;
        }
        let mut widget = toggle::paint(kind, style, theme, progress, line_height, hovered);
        if !label_fits {
            // An explicitly undersized control can paint its label outside the box.
            widget = widget.with_local_ink_bounds(kurbo::Rect::ZERO);
        }
        let widget = Arc::new(widget);
        placed.paint.widget = Some(widget.clone());
        self.tree
            .get_node_context_mut(placed.node_id)
            .unwrap()
            .widget = Some(widget);
        retained.toggle_geometry = Some(geometry);
    }
}
