//! Cached subtree hit testing.
use super::*;
use plico_renderer::Point;
use std::ops::Range;

pub(super) const MAX_LOCAL_HIT_PATCHES: usize = 8;

const HIT_BLOCK_SIZE: usize = 16;
const HIT_BLOCK_HEAD: u32 = 1 << 31;

pub(super) struct HitBlock {
    bounds: [f32; 4],
    after: Option<NonZeroUsize>,
    dirty: bool,
}

#[derive(Default)]
pub(super) enum HitInvalidation {
    #[default]
    Clean,
    Subtree(Range<usize>),
    Subtrees(Vec<Range<usize>>),
    Bounds,
    Topology,
}

impl HitCache {
    fn block_head_index(&self, index: usize) -> Option<usize> {
        let slot = self.block_members.get(index).copied().flatten()?.get();
        (slot & HIT_BLOCK_HEAD != 0).then(|| (slot & !HIT_BLOCK_HEAD) as usize - 1)
    }

    fn mark_member_block_dirty(&mut self, index: usize) {
        if let Some(slot) = self.block_members.get(index).copied().flatten() {
            self.blocks[(slot.get() & !HIT_BLOCK_HEAD) as usize - 1].dirty = true;
        }
    }

    fn rebuild_blocks(&mut self) {
        self.block_members.clear();
        self.blocks.clear();
        for parent in &self.subtrees {
            let mut cursor = parent.last_child;
            while cursor.is_some() {
                let mut members = [0; HIT_BLOCK_SIZE];
                let mut count = 0;
                while count < HIT_BLOCK_SIZE
                    && let Some(child) = cursor
                {
                    members[count] = child.get();
                    cursor = self.subtrees[child.get()].previous_sibling;
                    count += 1;
                }
                if count < HIT_BLOCK_SIZE {
                    break;
                }
                if self.block_members.is_empty() {
                    self.block_members.resize(self.subtrees.len(), None);
                }
                let id = u32::try_from(self.blocks.len() + 1)
                    .ok()
                    .filter(|&id| id < HIT_BLOCK_HEAD)
                    .and_then(std::num::NonZeroU32::new);
                let Some(id) = id else {
                    return;
                };
                // The head skips the entire block during hit testing. All
                // members share its index so a moved child can invalidate it.
                self.block_members[members[0]] =
                    std::num::NonZeroU32::new(id.get() | HIT_BLOCK_HEAD);
                for &member in &members[1..] {
                    self.block_members[member] = Some(id);
                }
                self.blocks.push(HitBlock {
                    bounds: [0.; 4],
                    after: cursor,
                    dirty: false,
                });
            }
        }
    }

    pub(crate) fn invalidate_topology(&mut self) {
        self.invalidation = HitInvalidation::Topology;
    }

    pub(crate) fn invalidate_bounds(&mut self) {
        if !matches!(self.invalidation, HitInvalidation::Topology) {
            self.invalidation = HitInvalidation::Bounds;
        }
    }

    pub(crate) fn invalidate_subtree(&mut self, range: Range<usize>) {
        let encloses = |outer: &Range<usize>, inner: &Range<usize>| {
            outer.start <= inner.start && inner.end <= outer.end
        };
        match &mut self.invalidation {
            HitInvalidation::Clean => self.invalidation = HitInvalidation::Subtree(range),
            HitInvalidation::Subtree(previous) => {
                if encloses(&range, previous) {
                    *previous = range;
                } else if !encloses(previous, &range) {
                    self.invalidation = HitInvalidation::Subtrees(vec![previous.clone(), range]);
                }
            }
            HitInvalidation::Subtrees(ranges) => {
                if ranges.iter().any(|old| encloses(old, &range)) {
                    return;
                }
                ranges.retain(|old| !encloses(&range, old));
                // Keep the queue bounded if input is quiet while many
                // independent areas animate across several frames.
                if ranges.is_empty() {
                    self.invalidation = HitInvalidation::Subtree(range);
                } else if ranges.len() >= MAX_LOCAL_HIT_PATCHES {
                    self.invalidation = HitInvalidation::Bounds;
                } else {
                    ranges.push(range);
                }
            }
            HitInvalidation::Bounds | HitInvalidation::Topology => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HitMode {
    Primary,
    Secondary,
    Surface,
    Inspect(Entity),
    Cursor,
}

impl Adapter {
    pub(crate) fn hit(&self, engine: &Engine, x: f64, y: f64) -> Option<Entity> {
        self.hit_impl(engine, x, y, HitMode::Primary)
    }

    pub(crate) fn hit_secondary(&self, engine: &Engine, x: f64, y: f64) -> Option<Entity> {
        self.hit_impl(engine, x, y, HitMode::Secondary)
    }

    pub(super) fn value_drop_target(&self, engine: &Engine, point: Point) -> Option<Entity> {
        let hit = self.hit_surface(engine, point)?;
        std::iter::successors(Some(hit), |&entity| engine.parent(entity)).find(|&entity| {
            self.modal_allows(engine, entity)
                && engine.node(entity).is_some_and(|node| !node.style.disabled)
                && engine.accepts_drag_value(entity)
        })
    }

    pub(crate) fn hit_surface(&self, engine: &Engine, point: Point) -> Option<Entity> {
        self.hit_impl(engine, point.x, point.y, HitMode::Surface)
    }

    pub(super) fn inspect_hit(
        &self,
        engine: &Engine,
        root: Entity,
        point: Point,
    ) -> Option<Entity> {
        if !self.visual_contains(self.backend_id(root)?, point.x, point.y) {
            return None;
        }
        self.hit_impl(engine, point.x, point.y, HitMode::Inspect(root))
    }

    pub(super) fn cursor_hit(&self, engine: &Engine, x: f64, y: f64) -> Option<Entity> {
        self.hit_impl(engine, x, y, HitMode::Cursor)
    }

    fn hit_impl(&self, engine: &Engine, x: f64, y: f64, mode: HitMode) -> Option<Entity> {
        let eligible = |entity| {
            engine.node(entity).is_some_and(|node| {
                (mode == HitMode::Surface
                    || (mode == HitMode::Cursor && node.style.cursor.is_some())
                    || node.interactive()
                    || node.style.gesture_input.is_some()
                    || node.style.tracks_pointer_drag
                    || node.label_target.is_some()
                    || node.style.input_field_focus
                    || (node.style.layout.focus_target
                        && node.style.tab_stop
                        && engine.text_input_client(entity).is_some())
                    || (mode == HitMode::Secondary
                        && (node.style.table_header_menu
                            || (node.style.table_size_probe.is_some()
                                && node.style.table_cell_menu)
                            || engine.has_context_menu(entity))))
                    && node.kind != Kind::Overlay
                    && (mode == HitMode::Surface
                        || !(node.style.disabled || node.style.checkbox_read_only))
                    && self.modal_allows(engine, entity)
            })
        };
        let target = |placed: &PlacedNode| {
            let entity = self.reverse.get(&placed.node_id).copied()?;
            if let HitMode::Inspect(root) = mode {
                return std::iter::successors(Some(entity), |&id| engine.parent(id))
                    .any(|id| id == root)
                    .then_some(Some(entity));
            }
            if eligible(entity) {
                return Some(Some(entity));
            }
            if mode != HitMode::Surface
                && !self.passive_popups.is_empty()
                && self.is_popup_panel(engine, entity)
                && engine
                    .parent(entity)
                    .is_some_and(|root| self.passive_popups.contains(&root))
                && self.modal_allows(engine, entity)
            {
                // Empty space in a nonmodal panel belongs to that panel.
                return Some(None);
            }
            // Sticky content covers lower siblings. Its own interactive
            // descendants were checked first. A plain cell falls back to the
            // enclosing control (for example its selectable table row).
            if (placed.paint.sticky_insets.horizontal() || placed.paint.sticky_insets.vertical())
                && self.modal_allows(engine, entity)
            {
                return Some(
                    std::iter::successors(engine.parent(entity), |&id| engine.parent(id))
                        .find(|&id| eligible(id)),
                );
            }
            None
        };
        for flight in self.shared_matches.flights.iter().rev() {
            for node in self.placed[flight.start..flight.end].iter().rev() {
                if self.visual_contains_node(node, x, y)
                    && let Some(hit) = target(node)
                {
                    return hit;
                }
            }
        }
        self.walk_hit(x, y, true, target).flatten()
    }

    /// Find the frontmost painted node, including passive nodes that block
    /// tooltips on controls behind them.
    pub(crate) fn visual_at(
        &self,
        point: Point,
        accepts: impl Fn(&PlacedNode) -> bool,
    ) -> Option<&PlacedNode> {
        self.find_visual_at(point, |node| accepts(node).then_some(node))
    }

    pub(crate) fn find_visual_at<'a, T>(
        &'a self,
        point: Point,
        mut target: impl FnMut(&'a PlacedNode) -> Option<T>,
    ) -> Option<T> {
        let (x, y) = (point.x, point.y);
        if !self.shared_matches.flights.is_empty() {
            // Preserve ordinary paint order for tooltip targeting while
            // pointer dispatch separately prioritizes shared flights.
            return self.placed.iter().rev().find_map(|node| {
                self.visual_contains_node(node, x, y)
                    .then(|| target(node))
                    .flatten()
            });
        }
        self.walk_hit(x, y, false, target)
    }

    fn walk_hit<'a, T>(
        &'a self,
        x: f64,
        y: f64,
        track_dispatch: bool,
        mut target: impl FnMut(&'a PlacedNode) -> Option<T>,
    ) -> Option<T> {
        if self.placed.is_empty() {
            return None;
        }
        self.refresh_hit_cache();
        // An omitted intermediate breaks the placed ancestor chain. Shared
        // elements in flight can also escape their former ancestor clips.
        let prune_clips =
            self.placed.len() == self.nodes.len() && self.shared_matches.flights.is_empty();
        let point = kurbo::Point::new(x, y);
        let contains = |bounds: [f32; 4]| {
            x >= f64::from(bounds[0])
                && y >= f64::from(bounds[1])
                && x < f64::from(bounds[2])
                && y < f64::from(bounds[3])
        };
        let mut checks = 0;
        let mut pruned = 0;
        let mut result = None;
        let mut index = 0;
        let mut returning_to_parent = false;
        let cache = self.hit.borrow();
        if !track_dispatch && cache.subtrees[0].end != self.placed.len() {
            return self.placed.iter().rev().find_map(|node| {
                self.visual_contains_node(node, x, y)
                    .then(|| target(node))
                    .flatten()
            });
        }
        // Like MyGO's hitIn, visit children from the end of paint order.
        // Each candidate either descends to its last child or advances to
        // its previous sibling, so a wide parent never fills a work stack.
        loop {
            let subtree = cache.subtrees[index];
            if !returning_to_parent
                && let Some(block) = cache
                    .block_head_index(index)
                    .map(|block| &cache.blocks[block])
                && !contains(block.bounds)
            {
                pruned += HIT_BLOCK_SIZE;
                if let Some(next) = block.after {
                    index = next.get();
                } else {
                    index = subtree.parent;
                    returning_to_parent = true;
                }
                continue;
            }
            if returning_to_parent
                || contains(subtree.bounds)
                    && (!prune_clips
                        || subtree.last_child.is_none()
                        || crate::presentation::node_clip_contains(&self.placed[index], point))
            {
                if !returning_to_parent && let Some(child) = subtree.last_child {
                    index = child.get();
                    continue;
                }
                checks += 1;
                let placed = &self.placed[index];
                if self.visual_contains_node(placed, x, y)
                    && let Some(hit) = target(placed)
                {
                    result = Some(hit);
                    break;
                }
            } else {
                pruned += 1;
            }
            if let Some(sibling) = subtree.previous_sibling {
                index = sibling.get();
                returning_to_parent = false;
            } else if index == 0 {
                break;
            } else {
                index = subtree.parent;
                returning_to_parent = true;
            }
        }
        if track_dispatch {
            drop(cache);
            let mut cache = self.hit.borrow_mut();
            cache.checks = checks;
            cache.pruned = pruned;
        }
        result
    }

    fn refresh_hit_cache(&self) {
        let mut cache = self.hit.borrow_mut();
        let invalidation = std::mem::take(&mut cache.invalidation);
        if cache.subtrees.len() != self.placed.len() {
            self.rebuild_hit_topology(&mut cache);
            return;
        }
        match invalidation {
            HitInvalidation::Clean => {}
            HitInvalidation::Topology => self.rebuild_hit_topology(&mut cache),
            HitInvalidation::Bounds => self.refresh_all_hit_bounds(&mut cache),
            HitInvalidation::Subtree(range) => {
                if cache
                    .subtrees
                    .get(range.start)
                    .is_none_or(|subtree| subtree.end != range.end)
                {
                    self.rebuild_hit_topology(&mut cache);
                    return;
                }
                let mut root = range.start;
                for index in range.rev() {
                    self.update_local_hit_bounds(&mut cache, index);
                }
                // As with the ancestor overflow tracking in MyGO 124b01c7,
                // include moved children that can extend beyond an ancestor box.
                while root != 0 {
                    root = cache.subtrees[root].parent;
                    if !self.update_local_hit_bounds(&mut cache, root) {
                        break;
                    }
                }
            }
            HitInvalidation::Subtrees(ranges) => self.refresh_hit_subtrees(&mut cache, ranges),
        }
    }

    fn refresh_hit_subtrees(&self, cache: &mut HitCache, ranges: Vec<Range<usize>>) {
        if ranges.iter().any(|range| {
            cache
                .subtrees
                .get(range.start)
                .is_none_or(|root| root.end != range.end)
        }) {
            self.rebuild_hit_topology(cache);
            return;
        }
        let visits: usize = ranges.iter().map(Range::len).sum();
        let mut ancestors = Vec::new();
        for range in &ranges {
            let mut root = range.start;
            while root != 0 {
                root = cache.subtrees[root].parent;
                ancestors.push(root);
                if visits + ancestors.len() >= cache.subtrees.len() {
                    self.refresh_all_hit_bounds(cache);
                    return;
                }
            }
        }
        for range in ranges {
            for index in range.rev() {
                self.update_local_hit_bounds(cache, index);
            }
        }
        // In preorder a parent's slot is always before its children. Merge
        // the ancestor paths, then give each parent all final child bounds.
        ancestors.sort_unstable();
        ancestors.dedup();
        for index in ancestors.into_iter().rev() {
            self.update_local_hit_bounds(cache, index);
        }
    }

    fn rebuild_hit_topology(&self, cache: &mut HitCache) {
        cache.subtrees.clear();
        cache
            .subtrees
            .resize(self.placed.len(), HitSubtree::default());
        let mut ancestors: Vec<usize> = Vec::new();
        for (index, placed) in self.placed.iter().enumerate() {
            let depth = placed.depth;
            while ancestors.len() > depth {
                let ended = ancestors.pop().unwrap();
                cache.subtrees[ended].end = index;
            }
            if let Some(&parent) = ancestors.last() {
                let previous = cache.subtrees[parent].last_child;
                cache.subtrees[index].parent = parent;
                cache.subtrees[index].previous_sibling = previous;
                cache.subtrees[parent].last_child = NonZeroUsize::new(index);
            }
            ancestors.push(index);
        }
        while let Some(ended) = ancestors.pop() {
            cache.subtrees[ended].end = self.placed.len();
        }
        cache.rebuild_blocks();
        self.refresh_all_hit_bounds(cache);
        cache.builds += 1;
    }

    fn refresh_all_hit_bounds(&self, cache: &mut HitCache) {
        for index in (0..cache.subtrees.len()).rev() {
            self.update_hit_bounds(cache, index, true);
        }
    }

    fn update_local_hit_bounds(&self, cache: &mut HitCache, index: usize) -> bool {
        let previous = cache.subtrees[index].bounds;
        self.update_hit_bounds(cache, index, false);
        let changed = previous != cache.subtrees[index].bounds;
        if changed {
            cache.mark_member_block_dirty(index);
        }
        changed
    }

    fn update_hit_bounds(&self, cache: &mut HitCache, index: usize, refresh_all_blocks: bool) {
        let rect = crate::presentation::node_visual_bounds(&self.placed[index]);
        let mut bounds = (rect[0] < rect[2] && rect[1] < rect[3]).then_some(rect);
        let mut child = cache.subtrees[index].last_child;
        while let Some(child_index) = child.map(NonZeroUsize::get) {
            if let Some(block) = cache.block_head_index(child_index) {
                let block = &mut cache.blocks[block];
                if refresh_all_blocks || block.dirty {
                    let mut block_bounds = None;
                    while child != block.after {
                        let member = &cache.subtrees[child.unwrap().get()];
                        block_bounds = union_bounds(block_bounds, member.bounds);
                        child = member.previous_sibling;
                    }
                    block.bounds = block_bounds.unwrap_or_default();
                    block.dirty = false;
                }
                bounds = union_bounds(bounds, block.bounds);
                child = block.after;
            } else {
                let child_node = &cache.subtrees[child_index];
                bounds = union_bounds(bounds, child_node.bounds);
                child = child_node.previous_sibling;
            }
        }
        cache.subtrees[index].bounds = bounds.unwrap_or_default();
    }

    #[doc(hidden)]
    pub fn hit_cache_stats(&self) -> (usize, usize, usize) {
        let cache = self.hit.borrow();
        (cache.builds, cache.checks, cache.pruned)
    }
}

fn union_bounds(current: Option<[f32; 4]>, next: [f32; 4]) -> Option<[f32; 4]> {
    if next[0] < next[2] && next[1] < next[3] {
        Some(current.map_or(next, |old| {
            [
                old[0].min(next[0]),
                old[1].min(next[1]),
                old[2].max(next[2]),
                old[3].max(next[3]),
            ]
        }))
    } else {
        current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_hit_invalidation_keeps_the_outermost_subtree_and_handles_disjoint_updates() {
        let mut cache = HitCache::default();
        cache.invalidate_subtree(4..6);
        cache.invalidate_subtree(2..8);
        cache.invalidate_subtree(6..7);
        assert!(
            matches!(cache.invalidation, HitInvalidation::Subtree(ref range) if *range == (2..8))
        );
        cache.invalidate_subtree(12..16);
        assert!(
            matches!(cache.invalidation, HitInvalidation::Subtrees(ref ranges) if ranges == &[2..8, 12..16])
        );
        cache.invalidate_subtree(0..20);
        assert!(
            matches!(cache.invalidation, HitInvalidation::Subtree(ref range) if *range == (0..20))
        );
        for start in (20..40).step_by(2) {
            cache.invalidate_subtree(start..start + 1);
        }
        assert!(matches!(cache.invalidation, HitInvalidation::Bounds));
        cache.invalidate_topology();
        cache.invalidate_subtree(2..8);
        assert!(matches!(cache.invalidation, HitInvalidation::Topology));
    }
}
