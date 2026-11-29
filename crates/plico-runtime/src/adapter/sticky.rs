//! Scroll-linked vertical placement after normal flow layout.
use super::Adapter;

impl Adapter {
    /// Shift sticky nodes within their scroll port after each fresh flatten.
    /// Taffy lays them out in normal flow; this pass applies the CSS sticky
    /// vertical constraints and its containing-block limit.
    pub(super) fn apply_sticky(&mut self) -> bool {
        let mut shifted = false;
        let mut index = 0;
        while index < self.placed.len() {
            let node = &self.placed[index];
            let insets = &node.paint.sticky_insets;
            if !insets.vertical() {
                index += 1;
                continue;
            }
            let parent = node.parent_node_id;
            let Some(container) = parent
                .and_then(|id| self.placed_indices.get(&id))
                .map(|&i| &self.placed[i])
            else {
                index += 1;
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
            let height = node.rect[3] - natural;
            let push = node.paint.sticky_push;
            let depth = node.depth;
            let mut end = index + 1;
            while end < self.placed.len() && self.placed[end].depth > depth {
                end += 1;
            }
            let next_sticky_top = push.then(|| {
                self.placed[end..]
                    .iter()
                    .take_while(|candidate| candidate.depth >= depth)
                    .find(|candidate| {
                        candidate.depth == depth
                            && candidate.parent_node_id == parent
                            && candidate.paint.sticky_insets.top().is_some()
                    })
                    .map(|candidate| candidate.rect[1])
            });
            let mut maximum = (parent_bottom - height - natural).max(0.);
            if let Some(Some(next_top)) = next_sticky_top {
                maximum = maximum.min((next_top - height - natural).max(0.));
            }
            let [top, bottom] = insets.resolve_vertical(port_bottom - port_top);
            let mut delta = bottom.map_or(0., |bottom| {
                (port_bottom - bottom - node.rect[3])
                    .min(0.)
                    .max((parent_top - natural).min(0.))
            });
            if let Some(top) = top {
                delta = delta.max((port_top + top - natural).min(maximum));
            }
            if delta.abs() > 0.01 {
                shifted = true;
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
            }
            index += 1;
        }
        shifted
    }
}
