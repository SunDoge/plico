//! In-flow row groups use the committed scroll clip, including headers,
//! nested columns and preceding lists. Offscreen spans need only two spacers.
use std::{hash::Hash, ops::Range};

use crate::{
    Edges, NodeId, Ui,
    tree::TreeInner,
    visibility::clipped_bounds,
    widgets::{ScrollAxis, ScrollWidget, box_, column},
};

pub(super) fn in_scroll(ui: &Ui<'_>) -> bool {
    let mut ancestor = Some(ui.parent);
    while let Some(id) = ancestor {
        let pod = ui.tree.pod(id);
        if let Some(widget) = pod.as_widget() {
            if widget.is_overlay() {
                break;
            }
            if let Some(scroll) = widget.as_any().downcast_ref::<ScrollWidget>()
                && scroll.axis() == ScrollAxis::Vertical
            {
                return true;
            }
        }
        ancestor = pod.parent;
    }
    false
}

fn visible(tree: &TreeInner, id: NodeId) -> Option<Range<f64>> {
    let pod = tree.pod(id);
    let bounds = pod.world_rect;
    let clip = clipped_bounds(tree, id, bounds, Edges::all(0.))?;
    let offset = |y| (y - bounds.y0) / pod.world_scale;
    Some(offset(clip.y0)..offset(clip.y1))
}

pub(crate) struct EmbeddedRows {
    count: usize,
    height: f32,
    generation: u64,
    width: f32,
    heights: Option<plico::VariableHeights>,
    mounted: Range<usize>,
    refill_end: usize,
}

impl EmbeddedRows {
    pub(crate) fn needs_refill(&self) -> bool {
        self.refill_end != 0
    }

    fn top(&mut self, index: usize) -> f64 {
        match &mut self.heights {
            Some(heights) => heights.top(index),
            None => index as f64 * f64::from(self.height),
        }
    }

    fn row_at(&mut self, y: f64) -> usize {
        match &mut self.heights {
            Some(heights) => heights.row_at(y),
            None => (y / f64::from(self.height)).floor() as usize,
        }
    }

    pub(crate) fn refresh(&mut self, tree: &TreeInner, id: NodeId) -> bool {
        self.refill_end = 0;
        let pod = tree.pod(id);
        let first = usize::from(self.mounted.start > 0);
        let Some(children) = pod.children.get(first..first + self.mounted.len()) else {
            // A rejected declaration may have left only a partial subtree.
            return true;
        };
        if let Some(heights) = &mut self.heights {
            let width = pod.size.width;
            if self.width != width {
                self.width = width;
                heights.clear_measurements();
            }
            for (index, &(_, node)) in self.mounted.clone().zip(children) {
                heights.set(index, tree.pod(node).size.height);
            }
        }
        let Some(view) = visible(tree, id) else {
            return !self.mounted.is_empty();
        };
        // Compare the actual laid out span, not stale estimates. A row may
        // wrap on resize, moving the start of the trailing spacer.
        let (Some(first), Some(last)) = (children.first(), children.last()) else {
            return self.count > 0;
        };
        let top = tree.pod(first.1).origin.y;
        let bottom = tree.pod(last.1);
        let end = bottom.origin.y + bottom.size.height;
        if self.heights.is_some()
            && self.mounted.end < self.count
            && view.start < f64::from(end)
            && view.end > f64::from(end) + 0.01
        {
            // Estimate only the uncovered part from the just measured rows.
            // A jump beyond the entire window must seek instead of filling the gap.
            let mean = f64::from(end - top) / children.len() as f64;
            let extra = ((view.end - f64::from(end)) / mean.max(1.)).ceil() as usize;
            self.refill_end = self.mounted.end.saturating_add(extra).min(self.count);
        }
        (self.mounted.start > 0 && view.start < f64::from(top) - 0.01)
            || (self.mounted.end < self.count && view.end > f64::from(end) + 0.01)
    }
}

pub(super) fn show<K: Hash>(
    ui: &mut Ui<'_>,
    count: usize,
    height: Option<f32>,
    overscan: usize,
    options: super::RowOptions<'_>,
    key: impl Fn(usize) -> K,
    mut render: impl FnMut(&mut Ui<'_>, usize),
) -> (NodeId, Range<usize>) {
    let (id, result) = column().width_full().shrink(0.).show_id(ui, |ui| {
        let id = ui.parent;
        let estimate = height.unwrap_or(options.estimate);
        let generation = options.generation;
        let mut rows = ui
            .tree
            .visibility
            .lists
            .remove(&id)
            .filter(|r| {
                r.heights.is_some() == height.is_none()
                    && r.generation == generation
                    && r.height == estimate
            })
            .unwrap_or_else(|| EmbeddedRows {
                count,
                height: estimate,
                generation,
                width: 0.,
                heights: height
                    .is_none()
                    .then(|| plico::VariableHeights::with_estimate(count, estimate)),
                mounted: 0..0,
                refill_end: 0,
            });
        rows.height = estimate;
        rows.count = count;
        if let Some(heights) = &mut rows.heights {
            heights.resize(count);
            heights.seed(options.estimates);
        }
        let range = if let Some(view) = visible(ui.tree, id) {
            let start = rows.row_at(view.start).saturating_sub(overscan).min(count);
            let end = rows
                .row_at(view.end)
                .saturating_add(1)
                .saturating_add(overscan)
                .min(count);
            start..end.max(rows.refill_end.min(count))
        } else {
            0..0
        };
        let top = rows.top(range.start);
        let tail = rows.top(count) - rows.top(range.end);
        if range.start > 0 {
            box_().width_full().height(top as f32).show(ui);
        }
        for index in range.clone() {
            let row = column().key(key(index)).width_full().shrink(0.);
            let row = if let Some(h) = height {
                row.height(h)
            } else {
                row
            };
            row.show(ui, |ui| render(ui, index));
        }
        if range.end < count {
            box_().width_full().height(tail as f32).show(ui);
        }
        rows.mounted = range;
        rows
    });
    let mut rows = result.inner;
    if let Some(i) = options.reveal.filter(|&i| i < count) {
        let top = rows.top(i) as f32;
        let region = options
            .reveal_region
            .map(|[a, b]| [top + a, top + b])
            .unwrap_or([top, rows.top(i + 1) as f32]);
        ui.reveal_in_scroll_region(id, region);
    }
    let range = rows.mounted.clone();
    ui.tree.visibility.lists.insert(id, rows);
    (id, range)
}
