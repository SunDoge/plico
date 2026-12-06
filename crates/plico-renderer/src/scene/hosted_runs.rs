use crate::layout::PlacedNode;

/// Consecutive static subtrees under the same parent. The path from the
/// hosted slot to the root and the scrollports always encode separately.
pub(super) struct HostedSiblingRuns {
    pub(super) slot: usize,
    ends: Vec<usize>,
    owners: Vec<usize>,
}

impl HostedSiblingRuns {
    pub(super) fn new(
        nodes: &[PlacedNode],
        slot: usize,
        scrollports: impl IntoIterator<Item = usize>,
    ) -> Self {
        let mut subtree_ends = vec![0; nodes.len()];
        for (index, node) in nodes.iter().enumerate().rev() {
            let mut end = index + 1;
            while end < nodes.len() && nodes[end].depth > node.depth {
                end = subtree_ends[end];
            }
            subtree_ends[index] = end;
        }

        let mut dynamic = vec![false; nodes.len()];
        let mut inline = vec![false; nodes.len()];
        let scrollports = scrollports
            .into_iter()
            .inspect(|&index| inline[index] = true);
        for mut index in std::iter::once(slot).chain(scrollports) {
            while !dynamic[index] {
                dynamic[index] = true;
                let Some(parent) = nodes[..index]
                    .iter()
                    .rposition(|node| node.depth < nodes[index].depth)
                else {
                    break;
                };
                index = parent;
            }
        }
        let mut ends = vec![0; nodes.len()];
        let mut owners = vec![usize::MAX; nodes.len()];
        let parents = dynamic
            .iter()
            .enumerate()
            .filter(|&(index, marked)| *marked && !inline[index])
            .map(|(index, _)| Some(index));
        for parent in std::iter::once(None).chain(parents) {
            let mut start = parent.map_or(0, |index| index + 1);
            let limit = parent.map_or(nodes.len(), |index| subtree_ends[index]);
            while start < limit {
                let mut end = subtree_ends[start];
                if !dynamic[start] && nodes[start].paint.flags.joined_edge().is_none() {
                    // The parent emits joined outlines after its children.
                    // Keep each node that contributes one visible to that walk.
                    for _ in 1..32 {
                        if end == limit
                            || dynamic[end]
                            || nodes[end].paint.flags.joined_edge().is_some()
                        {
                            break;
                        }
                        end = subtree_ends[end];
                    }
                    if end > subtree_ends[start] {
                        ends[start] = end;
                        owners[start..end].fill(start);
                    }
                }
                start = end;
            }
        }
        Self { slot, ends, owners }
    }

    pub(super) fn owner(&self, index: usize) -> usize {
        let owner = self.owners[index];
        if owner == usize::MAX { index } else { owner }
    }

    pub(super) fn end(&self, start: usize) -> Option<usize> {
        let end = self.ends[start];
        (end != 0).then_some(end)
    }
}
