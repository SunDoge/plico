//! Scroll-linked vertical placement after normal flow layout.
use super::Adapter;
use std::ops::Range;

impl Adapter {
    /// Shift sticky nodes within their scroll port after each fresh flatten.
    /// Taffy lays them out in normal flow; this pass applies the CSS sticky
    /// vertical constraints and its containing-block limit.
    pub(super) fn apply_sticky(&mut self, recompose: bool, projected: Option<Range<usize>>) {
        let positions = if let Some(range) = projected {
            let indices = &self.vertical_sticky_indices;
            let start = indices.partition_point(|index| *index < range.start);
            let end = indices.partition_point(|index| *index < range.end);
            start..end
        } else {
            self.shifted_vertical_sticky.clear();
            0..self.vertical_sticky_indices.len()
        };
        let mut pending = None;
        for position in positions {
            let index = self.vertical_sticky_indices[position];
            let node = &self.placed[index];
            let insets = &node.paint.sticky_insets;
            let parent = node.parent_node_id;
            let Some(container) = parent
                .and_then(|id| self.placed_indices.get(&id))
                .map(|&i| &self.placed[i])
            else {
                continue;
            };
            let mut port = container;
            while !port.scroll.scrollable[1] {
                let Some(&i) = port
                    .parent_node_id
                    .and_then(|id| self.placed_indices.get(&id))
                else {
                    break;
                };
                port = &self.placed[i];
            }
            let [_, port_top, _, port_bottom] = port.scroll.port;
            let parent_top = container.content_origin[1] - container.scroll.offset[1];
            let parent_bottom = parent_top
                + container.content_size[1]
                + if container.scroll.scrollable[1] {
                    container.scroll.range[1]
                } else {
                    0.
                };
            let natural = node.rect[1];
            let push = node.paint.sticky_push;
            let depth = node.depth;
            let mut end = index + 1;
            while end < self.placed.len() && self.placed[end].depth > depth {
                end += 1;
            }
            let next_sticky_top = push.then(|| {
                self.vertical_sticky_indices[position + 1..]
                    .iter()
                    .copied()
                    .skip_while(|&candidate| candidate < end)
                    .map(|candidate| &self.placed[candidate])
                    .take_while(|candidate| candidate.depth >= depth)
                    .find(|candidate| {
                        candidate.depth == depth
                            && candidate.parent_node_id == parent
                            && candidate.paint.sticky_insets.top().is_some()
                    })
                    .map(|candidate| candidate.rect[1])
            });
            let margins = self
                .tree
                .layout(node.node_id)
                .map_or([0.; 2], |layout| [layout.margin.top, layout.margin.bottom]);
            let mut delta = insets.vertical_shift(
                [natural, node.rect[3]],
                margins,
                [parent_top, parent_bottom],
                [port_top, port_bottom],
            );
            if let Some(Some(next_top)) = next_sticky_top {
                delta = delta.min((next_top - node.rect[3]).max(0.));
            }
            if delta.abs() > 0.01 {
                self.shifted_vertical_sticky.insert(node.node_id);
                // Nested sticky shifts belong to the enclosing pending
                // range, so each affected subtree is recomposed just once.
                if recompose
                    && pending.is_none_or(|(_, end)| index >= end)
                    && let Some((root, _)) = pending.replace((node.node_id, end))
                {
                    self.update_presentation_subtree(root);
                }
                for node in &mut self.placed[index..end] {
                    node.rect[1] += delta;
                    node.rect[3] += delta;
                    node.content_origin[1] += delta;
                    if let Some(clip) = &mut node.own_clip {
                        clip[1] += delta;
                        clip[3] += delta;
                    }
                    node.scroll.port[1] += delta;
                    node.scroll.port[3] += delta;
                }
            } else {
                self.shifted_vertical_sticky.remove(&node.node_id);
            }
        }
        if let Some((root, _)) = pending {
            self.update_presentation_subtree(root);
        }
    }
}
