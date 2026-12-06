use super::*;

#[derive(Default)]
pub(super) struct HoverRegions {
    observed: HashMap<Entity, bool>,
    active: Vec<Entity>,
    next: HashSet<Entity>,
}

impl HoverRegions {
    pub(super) fn observe(&mut self, entity: Entity) -> bool {
        *self.observed.entry(entity).or_default()
    }

    pub(super) fn remove(&mut self, entity: &Entity) {
        if self.observed.remove(entity) == Some(true) {
            self.active.retain(|active| active != entity);
        }
    }

    fn synchronize(&mut self) -> bool {
        let mut changed = false;
        for entity in self.active.drain(..) {
            if !self.next.contains(&entity)
                && let Some(hovered) = self.observed.get_mut(&entity)
            {
                *hovered = false;
                changed = true;
            }
        }
        for entity in self.next.drain() {
            if let Some(hovered) = self.observed.get_mut(&entity) {
                changed |= !*hovered;
                *hovered = true;
                self.active.push(entity);
            }
        }
        changed
    }
}

impl Engine {
    /// Number of nodes that queried geometric hover.
    #[doc(hidden)]
    pub fn hover_region_count(&self) -> usize {
        self.hover_regions.borrow().observed.len()
    }

    /// Resolve geometric hover directly for each observer.
    pub fn update_hover_regions(&self, mut contains: impl FnMut(Entity) -> bool) -> bool {
        let mut regions = self.hover_regions.borrow_mut();
        let HoverRegions {
            observed, active, ..
        } = &mut *regions;
        active.clear();
        let mut changed = false;
        for (&entity, hovered) in observed {
            let next = self
                .nodes
                .get(entity)
                .is_some_and(|node| !node.style.disabled)
                && contains(entity);
            changed |= *hovered != next;
            *hovered = next;
            if next {
                active.push(entity);
            }
        }
        self.notify_hover_regions_changed(changed)
    }

    /// Resolve geometric hover from a host traversal of all nodes under the pointer.
    #[doc(hidden)]
    pub fn update_hover_regions_from_hits(
        &self,
        visit: impl FnOnce(&mut dyn FnMut(Entity)),
    ) -> bool {
        let mut regions = self.hover_regions.borrow_mut();
        let HoverRegions { observed, next, .. } = &mut *regions;
        visit(&mut |entity| {
            if observed.contains_key(&entity)
                && self
                    .nodes
                    .get(entity)
                    .is_some_and(|node| !node.style.disabled)
            {
                next.insert(entity);
            }
        });
        self.notify_hover_regions_changed(regions.synchronize())
    }

    fn notify_hover_regions_changed(&self, changed: bool) -> bool {
        if changed {
            self.declaration_context_revision
                .set(self.declaration_context_revision.get().wrapping_add(1));
        }
        changed
    }
}
