//! Hierarchical table sharing the table body and the outline tree model.
use super::{Hash, OutlineState};
use crate::widgets::TableState;

/// Selection and columns live on the table, expansion lives on the tree.
#[derive(Clone, Debug)]
pub struct OutlineTableState<K> {
    pub table: TableState,
    tree: OutlineState<K>,
}

impl<K: Eq + Hash> PartialEq for OutlineTableState<K> {
    fn eq(&self, other: &Self) -> bool {
        self.table == other.table && self.tree == other.tree
    }
}

impl<K> Default for OutlineTableState<K> {
    fn default() -> Self {
        Self {
            table: TableState::default(),
            tree: OutlineState::default(),
        }
    }
}

impl<K: Clone + Eq + Hash> OutlineTableState<K> {
    pub fn set_expanded(&mut self, key: K, expanded: bool) -> bool {
        self.tree.set_expanded(key, expanded)
    }

    pub fn is_expanded(&self, key: &K) -> bool {
        self.tree.is_expanded(key)
    }

    pub fn row_count(&self) -> usize {
        self.tree.row_count()
    }

    pub fn item(&self, index: usize) -> Option<&K> {
        self.tree.item(index)
    }

    pub fn depth(&self, index: usize) -> Option<usize> {
        self.tree.depth(index)
    }

    pub fn tree(&self) -> &OutlineState<K> {
        &self.tree
    }

    pub fn tree_mut(&mut self) -> &mut OutlineState<K> {
        &mut self.tree
    }
}
