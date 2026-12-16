//! Scroll section headers following the MyGO ui/sticky.go placement and
//! ui/paint.go paint-order rules (MIT, e577a4d76f94326295a74b8d543c10faebe784f0).

use crate::{NodeId, tree::TreeInner};
use plico_renderer::Scene;

use super::{PaintCx, ScrollAxis};

#[derive(Default)]
pub(super) struct Headers {
    ids: Vec<NodeId>,
    geometry: Vec<Header>,
}

struct Header {
    start: f32,
    extent: f32,
    inset: f32,
}

impl Headers {
    pub(super) fn clear(&mut self) {
        self.ids.clear();
        self.geometry.clear();
    }

    pub(super) fn push(&mut self, id: NodeId, start: f32, extent: f32, inset: f32) {
        self.ids.push(id);
        self.geometry.push(Header {
            start,
            extent,
            inset,
        });
    }

    pub(super) fn ids(&self) -> &[NodeId] {
        &self.ids
    }

    pub(super) fn position(
        &self,
        tree: &mut TreeInner,
        axis: ScrollAxis,
        offset: f32,
        border: f32,
        content_end: f32,
        right_edge: Option<f32>,
    ) {
        let mut end = content_end - offset;
        for (&id, header) in self.ids.iter().zip(&self.geometry).rev() {
            let natural = header.start - offset;
            let leading = natural.max(header.inset + border);
            let along = leading.min((end - header.extent).max(natural));
            let origin = tree.pod(id).origin;
            let (cross, _) = axis.orient(origin.x, origin.y);
            let along = right_edge.map_or(along, |edge| edge - along - header.extent);
            // Only the actual header displacement counts, including when pinned.
            tree.pod_mut(id).origin = axis.point(cross, along);
            end = natural;
        }
    }

    pub(super) fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let mut headers = self.ids.iter().copied().peekable();
        for index in 0..cx.tree.pod(cx.node_id).children.len() {
            let child = cx.tree.pod(cx.node_id).children[index].1;
            if headers.peek() == Some(&child) {
                headers.next();
            } else {
                cx.paint_child(child, scene);
            }
        }
        for &id in &self.ids {
            cx.paint_child(id, scene);
        }
    }
}
