//! Virtual tree based on MyGO ui/outline.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
mod outline_table;
pub use outline_table::OutlineTableState;

use super::collection::{PrefixSearch, RowSpan};
use hashbrown::{HashTable, hash_table::Entry};
use std::{
    collections::HashSet,
    hash::{BuildHasher, Hash, RandomState},
};

#[derive(Clone, Debug, PartialEq)]
struct Item<K> {
    key: K,
    depth: usize,
    parent: Option<usize>,
    branch: bool,
}

/// Controlled outline selection and expansion, keyed by item identity.
#[derive(Clone, Debug)]
pub struct OutlineState<K> {
    pub selected: Option<K>,
    pub selection: Option<HashSet<K>>,
    opened: HashSet<K>,
    flattened: Vec<Item<K>>,
    indices: HashTable<usize>,
    index_hash: RandomState,
    cached_roots: Vec<K>,
    cached_generation: Option<u64>,
    pivot: Option<K>,
    span: RowSpan,
    search: PrefixSearch,
}

impl<K: Eq + Hash> PartialEq for OutlineState<K> {
    fn eq(&self, other: &Self) -> bool {
        self.selected == other.selected
            && self.selection == other.selection
            && self.opened == other.opened
            && self.pivot == other.pivot
            && self.span == other.span
            && self.search == other.search
            && self.cached_generation == other.cached_generation
            && if self.cached_generation.is_some() {
                self.cached_roots == other.cached_roots
            } else {
                self.flattened == other.flattened
            }
    }
}

impl<K> Default for OutlineState<K> {
    fn default() -> Self {
        Self {
            selected: None,
            selection: None,
            opened: HashSet::new(),
            flattened: Vec::new(),
            indices: HashTable::new(),
            index_hash: RandomState::new(),
            cached_roots: Vec::new(),
            cached_generation: None,
            pivot: None,
            span: RowSpan::default(),
            search: PrefixSearch::default(),
        }
    }
}

impl<K: Clone + Eq + Hash> OutlineState<K> {
    pub fn is_expanded(&self, key: &K) -> bool {
        self.opened.contains(key)
    }

    pub fn set_expanded(&mut self, key: K, expanded: bool) -> bool {
        let modified = if expanded {
            self.opened.insert(key)
        } else {
            self.opened.remove(&key)
        };
        if modified {
            self.cached_generation = None;
        }
        modified
    }

    pub fn row_count(&self) -> usize {
        self.flattened.len()
    }

    pub fn item(&self, index: usize) -> Option<&K> {
        self.flattened.get(index).map(|row| &row.key)
    }

    fn index_of(&self, key: &K) -> Option<usize> {
        self.indices
            .find(self.index_hash.hash_one(key), |&index| {
                self.flattened[index].key == *key
            })
            .copied()
    }

    pub fn depth(&self, index: usize) -> Option<usize> {
        self.flattened.get(index).map(|row| row.depth)
    }

    pub fn is_branch(&self, index: usize) -> bool {
        self.flattened.get(index).is_some_and(|row| row.branch)
    }

    pub fn parent_index(&self, index: usize) -> Option<usize> {
        self.flattened.get(index).and_then(|row| row.parent)
    }

    pub fn sync_hierarchy<'a>(
        &mut self,
        roots: &'a [K],
        children: &impl Fn(&K) -> Option<&'a [K]>,
        generation: Option<u64>,
    ) -> bool
    where
        K: 'a,
    {
        self.refresh(roots, children, generation)
    }

    fn refresh<'a>(
        &mut self,
        roots: &'a [K],
        children: &impl Fn(&K) -> Option<&'a [K]>,
        generation: Option<u64>,
    ) -> bool
    where
        K: 'a,
    {
        // MyGO uses generation zero for a live hierarchy, just like an
        // omitted revision. Both Outline and OutlineTable use this cache.
        let generation = generation.filter(|&revision| revision != 0);
        if generation.is_some()
            && generation == self.cached_generation
            && roots == self.cached_roots
        {
            return false;
        }
        self.cached_generation = generation;
        if generation.is_some() && roots != self.cached_roots {
            self.cached_roots.clear();
            self.cached_roots.extend_from_slice(roots);
        }
        let mut parents = Vec::new();
        if let Some(mut at) = self.selected.as_ref().and_then(|key| self.index_of(key)) {
            while let Some(parent) = self.flattened[at].parent {
                parents.push(self.flattened[parent].key.clone());
                at = parent;
            }
        }
        self.flattened.clear();
        self.indices.clear();
        let mut levels = vec![(roots.iter(), None)];
        let hash = |key: &K| self.index_hash.hash_one(key);
        while let Some((items, parent)) = levels.last_mut() {
            let Some(key) = items.next() else {
                levels.pop();
                continue;
            };
            // Keep keys only in the rows. Probe the index once, comparing
            // full keys for collisions and duplicate/cyclic tree entries.
            let Entry::Vacant(entry) = self.indices.entry(
                hash(key),
                |&index| self.flattened[index].key == *key,
                |&index| hash(&self.flattened[index].key),
            ) else {
                continue;
            };
            let descendants = children(key);
            let index = self.flattened.len();
            let depth = parent.map_or(0, |p: usize| self.flattened[p].depth + 1);
            self.flattened.push(Item {
                key: key.clone(),
                depth,
                parent: *parent,
                branch: descendants.is_some(),
            });
            entry.insert(index);
            if let Some(items) = descendants
                && self.opened.contains(key)
            {
                levels.push((items.iter(), Some(index)));
            }
        }
        if self
            .selected
            .as_ref()
            .is_some_and(|key| self.index_of(key).is_none())
            && let Some(parent) = parents
                .into_iter()
                .find(|parent| self.index_of(parent).is_some())
        {
            if let Some(selection) = &mut self.selection {
                selection.clear();
                selection.insert(parent.clone());
            }
            self.pivot = Some(parent.clone());
            self.span = RowSpan::default();
            self.selected = Some(parent);
            return true;
        }
        false
    }
}
