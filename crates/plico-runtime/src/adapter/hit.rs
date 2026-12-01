//! Cached subtree hit testing.
use super::*;
use plico_renderer::Point;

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

    pub(super) fn hit_secondary(&self, engine: &Engine, x: f64, y: f64) -> Option<Entity> {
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
        if self.placed.is_empty() {
            return None;
        }
        let eligible = |entity| {
            engine.node(entity).is_some_and(|node| {
                (mode == HitMode::Surface
                    || (mode == HitMode::Cursor && node.style.cursor.is_some())
                    || interactive(node.kind)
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
                if self.visual_contains(node.node_id, x, y)
                    && let Some(hit) = target(node)
                {
                    return hit;
                }
            }
        }
        if self.hit.borrow().dirty || self.hit.borrow().subtrees.len() != self.placed.len() {
            self.rebuild_hit_cache();
        }
        let contains = |bounds: [f32; 4]| {
            x >= f64::from(bounds[0])
                && y >= f64::from(bounds[1])
                && x < f64::from(bounds[2])
                && y < f64::from(bounds[3])
        };
        let mut checks = 0;
        let mut pruned = 0;
        let mut result = None;
        let mut tasks = vec![(0, false)];
        let cache = self.hit.borrow();
        while let Some((index, visited)) = tasks.pop() {
            let subtree = cache.subtrees[index];
            if !contains(subtree.bounds) {
                pruned += 1;
                continue;
            }
            if !visited {
                // Children are pushed in source order and popped in reverse,
                // preserving placed.iter().rev() hit priority. The parent is
                // tested only after every descendant.
                tasks.push((index, true));
                let mut child = subtree.first_child;
                while let Some(index) = child {
                    tasks.push((index, false));
                    child = cache.subtrees[index].next_sibling;
                }
                continue;
            }
            checks += 1;
            let placed = &self.placed[index];
            if !self.visual_contains(placed.node_id, x, y) {
                continue;
            }
            if let Some(hit) = target(placed) {
                result = hit;
                break;
            }
        }
        drop(cache);
        let mut cache = self.hit.borrow_mut();
        cache.checks = checks;
        cache.pruned = pruned;
        result
    }
    pub(super) fn rebuild_hit_cache(&self) {
        let mut cache = self.hit.borrow_mut();
        cache.subtrees.clear();
        cache
            .subtrees
            .resize(self.placed.len(), HitSubtree::default());
        let mut ancestors: Vec<usize> = Vec::new();
        let mut last_children: Vec<Option<usize>> = vec![None; self.placed.len()];
        for (index, placed) in self.placed.iter().enumerate() {
            let depth = placed.depth;
            while ancestors.len() > depth {
                let ended = ancestors.pop().unwrap();
                cache.subtrees[ended].end = index;
            }
            if let Some(&parent) = ancestors.last() {
                let first = &mut cache.subtrees[parent].first_child;
                if first.is_none() {
                    *first = Some(index);
                }
                if let Some(previous) = last_children[parent] {
                    cache.subtrees[previous].next_sibling = Some(index);
                }
                last_children[parent] = Some(index);
            }
            ancestors.push(index);
        }
        while let Some(ended) = ancestors.pop() {
            cache.subtrees[ended].end = self.placed.len();
        }
        for (index, placed) in self.placed.iter().enumerate().rev() {
            let rect = self.visual_bounds(placed.node_id).unwrap_or(placed.rect);
            let mut bounds = (rect[0] < rect[2] && rect[1] < rect[3]).then_some(rect);
            let mut child = cache.subtrees[index].first_child;
            while let Some(child_index) = child {
                let child_bounds = cache.subtrees[child_index].bounds;
                if child_bounds[0] < child_bounds[2] && child_bounds[1] < child_bounds[3] {
                    bounds = Some(bounds.map_or(child_bounds, |old| {
                        [
                            old[0].min(child_bounds[0]),
                            old[1].min(child_bounds[1]),
                            old[2].max(child_bounds[2]),
                            old[3].max(child_bounds[3]),
                        ]
                    }));
                }
                child = cache.subtrees[child_index].next_sibling;
            }
            cache.subtrees[index].bounds = bounds.unwrap_or_default();
        }
        cache.builds += 1;
        cache.dirty = false;
    }
    #[doc(hidden)]
    pub fn hit_cache_stats(&self) -> (usize, usize, usize) {
        let cache = self.hit.borrow();
        (cache.builds, cache.checks, cache.pruned)
    }
}
