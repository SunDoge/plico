use super::*;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Session {
    items: Vec<CommandItem>,
    pub(super) matches: Vec<usize>,
    pub(super) selected: Option<usize>,
    pub(super) last_query: String,
    pub(super) shown: bool,
    pub(super) modal: ModalState,
    pub(super) scroll: crate::ScrollState,
    pub(super) row_height: f32,
}

impl Session {
    pub(super) fn refresh(&mut self, items: &[CommandItem], query: &str, opening: bool) -> bool {
        let query_changed = query != self.last_query;
        let changed = self.items != items;
        if !opening && !query_changed && !changed {
            return false;
        }
        let old = self
            .selected
            .filter(|_| !opening && !query_changed)
            .map(|i| self.items[self.matches[i]].id.clone());
        if changed {
            let mut ids = HashSet::with_capacity(items.len());
            assert!(
                items
                    .iter()
                    .all(|it| !it.id.is_empty() && ids.insert(&it.id)),
                "command IDs must be nonempty and unique"
            );
            self.items.clear();
            self.items.extend_from_slice(items);
        }
        query.clone_into(&mut self.last_query);
        self.matches = search::rank(items, query);
        let mut enabled = self
            .matches
            .iter()
            .enumerate()
            .filter(|&(_, &i)| !items[i].disabled);
        self.selected = old
            .as_ref()
            .and_then(|id| enabled.clone().find(|&(_, &i)| items[i].id == *id))
            .or_else(|| enabled.next())
            .map(|(index, _)| index);
        old.is_none()
            || self
                .selected
                .is_none_or(|index| old.as_ref() != Some(&items[self.matches[index]].id))
    }

    pub(super) fn step(&mut self, nav: Option<InputNavigation>) -> bool {
        let (forward, count) = match nav {
            Some(InputNavigation::Next) => (true, 1),
            Some(InputNavigation::Previous) => (false, 1),
            Some(InputNavigation::PageDown) => (true, 8),
            Some(InputNavigation::PageUp) => (false, 8),
            _ => return false,
        };
        let Some(mut index) = self.selected else {
            return false;
        };
        let mut remaining = count;
        while remaining > 0 {
            let next = if forward {
                index.checked_add(1)
            } else {
                index.checked_sub(1)
            };
            let Some(next) = next.filter(|&i| i < self.matches.len()) else {
                break;
            };
            index = next;
            if !self.items[self.matches[index]].disabled {
                self.selected = Some(index);
                remaining -= 1;
            }
        }
        true
    }
}
