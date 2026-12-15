//! Visibility thresholds are resolved against committed scrollport and clip geometry.
use rustc_hash::FxHashMap;

use kurbo::Rect;

use crate::{Edges, NodeId, tree::TreeInner, widgets::ScrollWidget};

#[derive(Default)]
pub(crate) struct Visibility {
    by_node: FxHashMap<NodeId, Vec<Observation>>,
    pub(crate) lists: FxHashMap<NodeId, crate::widgets::EmbeddedRows>,
}

struct Observation {
    amount: f32,
    margin: Edges<f32>,
    active: bool,
    visible: bool,
}

impl Visibility {
    pub(crate) fn begin(&mut self, node: NodeId) {
        if let Some(queries) = self.by_node.get_mut(&node) {
            for query in queries {
                query.active = false;
            }
        }
    }

    pub(crate) fn finish(&mut self, node: NodeId) {
        // A plain column can reuse a former row group's slot. Groups renew
        // their registration after the column declaration finishes.
        if !self.lists.is_empty() {
            self.lists.remove(&node);
        }
        if let Some(queries) = self.by_node.get_mut(&node) {
            queries.retain(|query| query.active);
            if queries.is_empty() {
                self.remove(node);
            }
        }
    }

    pub(crate) fn remove(&mut self, node: NodeId) {
        self.by_node.remove(&node);
        self.lists.remove(&node);
    }

    pub(crate) fn observe(&mut self, node: NodeId, amount: f32, margin: Edges<f32>) -> bool {
        if ![amount, margin.top, margin.right, margin.bottom, margin.left]
            .into_iter()
            .all(f32::is_finite)
        {
            return false;
        }
        let amount = amount.clamp(0., 1.);
        let queries = self.by_node.entry(node).or_default();
        if let Some(query) = queries
            .iter_mut()
            .find(|query| query.amount == amount && query.margin == margin)
        {
            query.active = true;
            return query.visible;
        }
        queries.push(Observation {
            amount,
            margin,
            active: true,
            visible: false,
        });
        false
    }

    pub(crate) fn needs_refill(&self) -> bool {
        self.lists.values().any(|list| list.needs_refill())
    }

    pub(crate) fn refresh(&mut self, tree: &mut TreeInner) -> bool {
        let mut changed = false;
        for (&node, list) in &mut self.lists {
            if list.refresh(tree, node) {
                changed = true;
                // A memo around a list depends on the scroll window too.
                let mut parent = tree.pod(node).parent;
                while let Some(id) = parent {
                    let pod = tree.pod_mut(id);
                    if let Some(scope) = pod.widget.as_deref_mut().and_then(|w| {
                        w.as_any_mut()
                            .downcast_mut::<crate::tree::PassThroughWidget>()
                    }) {
                        scope.dep = None;
                    }
                    parent = pod.parent;
                }
            }
        }
        for (&node, queries) in &mut self.by_node {
            let mut last = None;
            for query in queries {
                let fraction = match last {
                    Some((margin, fraction)) if margin == query.margin => fraction,
                    _ => {
                        let value = visible_fraction(tree, node, query.margin);
                        last = Some((query.margin, value));
                        value
                    }
                };
                let visible = fraction > 0. && fraction >= f64::from(query.amount) * (1. - 1e-5);
                changed |= query.visible != visible;
                query.visible = visible;
            }
        }
        changed
    }
}

fn with_margin(rect: Rect, margin: Edges<f32>) -> Rect {
    let x0 = rect.x0 - f64::from(margin.left);
    let y0 = rect.y0 - f64::from(margin.top);
    Rect::new(
        x0,
        y0,
        (rect.x1 + f64::from(margin.right)).max(x0),
        (rect.y1 + f64::from(margin.bottom)).max(y0),
    )
}

pub(crate) fn is_paint_visible(tree: &TreeInner, node: NodeId) -> bool {
    let Some(pod) = tree.get_pod(node) else {
        return false;
    };
    let [x, y] = pod
        .widget
        .as_deref()
        .map_or([0.; 2], crate::Widget::paint_outset);
    let bounds = pod.world_rect.inflate(
        f64::from(x) * pod.world_scale,
        f64::from(y) * pod.world_scale,
    );
    clipped_bounds(tree, node, bounds, Edges::all(0.)).is_some()
}

fn visible_fraction(tree: &TreeInner, node: NodeId, margin: Edges<f32>) -> f64 {
    let Some(bounds) = tree.get_pod(node).map(|pod| pod.world_rect) else {
        return 0.;
    };
    let area = bounds.area();
    if area <= 0. {
        return 0.;
    }
    clipped_bounds(tree, node, bounds, margin).map_or(0., |visible| visible.area() / area)
}

pub(crate) fn clipped_bounds(
    tree: &TreeInner,
    node: NodeId,
    bounds: Rect,
    margin: Edges<f32>,
) -> Option<Rect> {
    let viewport = Rect::new(
        0.,
        0.,
        f64::from(tree.viewport.width),
        f64::from(tree.viewport.height),
    );
    let mut visible = bounds.intersect(with_margin(viewport, margin));
    let mut current = node;
    while let Some(pod) = tree.get_pod(current) {
        if pod.layout_hidden {
            return None;
        }
        if pod.widget.as_deref().is_some_and(crate::Widget::is_overlay) {
            break;
        }
        let Some(parent_id) = pod.parent else {
            break;
        };
        let Some(parent) = tree.get_pod(parent_id) else {
            break;
        };
        if let Some(widget) = parent.widget.as_deref()
            && widget.clips_children()
        {
            let clip = if widget.as_any().is::<ScrollWidget>() {
                with_margin(parent.world_rect, margin)
            } else {
                parent.world_rect
            };
            visible = visible.intersect(clip);
            if visible.area() == 0. {
                return None;
            }
        }
        current = parent_id;
    }
    (visible.area() > 0.).then_some(visible)
}
