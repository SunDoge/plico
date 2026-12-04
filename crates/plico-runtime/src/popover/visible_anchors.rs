use std::collections::HashMap;
use taffy::NodeId;

/// Resolve visible anchors by identity within one placement projection. Visit
/// each node at most once and preserve the first match in painter order.
#[derive(Default)]
pub(super) struct VisibleAnchors {
    first: HashMap<u64, NodeId>,
    visited: usize,
}

impl VisibleAnchors {
    pub(super) fn find(
        &mut self,
        nodes: impl Iterator<Item = NodeId>,
        token: u64,
        mut anchor_id: impl FnMut(NodeId) -> Option<u64>,
    ) -> Option<NodeId> {
        if let Some(&node) = self.first.get(&token) {
            return Some(node);
        }
        for node in nodes.skip(self.visited) {
            self.visited += 1;
            if let Some(id) = anchor_id(node) {
                self.first.entry(id).or_insert(node);
                if id == token {
                    return Some(node);
                }
            }
        }
        None
    }

    pub(super) fn clear(&mut self) {
        self.first.clear();
        self.visited = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_once_preserving_the_first_match_until_the_projection_changes() {
        let nodes = [1_u64, 2, 3, 4].map(NodeId::from);
        let [first, second, duplicate, last] = nodes;
        let mut index = VisibleAnchors::default();
        let mut visits = 0;
        let mut anchor = |node| {
            visits += 1;
            match node {
                id if id == first || id == duplicate => Some(10),
                id if id == last => Some(20),
                _ => None,
            }
        };
        assert_eq!(index.find(nodes.into_iter(), 10, &mut anchor), Some(first));
        assert_eq!(index.find(nodes.into_iter(), 20, &mut anchor), Some(last));
        assert_eq!(index.find(nodes.into_iter(), 10, &mut anchor), Some(first));
        assert_eq!(index.find(nodes.into_iter(), 30, &mut anchor), None);
        assert_eq!(visits, nodes.len());

        index.clear();
        let reordered = [duplicate, second, first, last];
        assert_eq!(
            index.find(reordered.into_iter(), 10, |_| Some(10)),
            Some(duplicate)
        );
    }
}
