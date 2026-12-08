//! Extend an active selection with the same frame clock as its viewport.

use std::time::Duration;

use kurbo::Point;
use plico::edge_scroll_speed;

use crate::{
    DirtyFlags, NodeId,
    tree::TreeInner,
    widgets::{ScrollAxis, ScrollWidget},
};

use super::{Selection, visible_bounds};

pub(super) struct DragPoint {
    pub position: Point,
    pub last_tick: Duration,
}

impl Selection {
    fn edge_scroll_target(&self, tree: &TreeInner) -> Option<(NodeId, f32)> {
        let drag = self.drag.as_ref()?;
        let point = drag.edge.as_ref()?.position;
        let node = drag.initial.anchor.node;
        if !tree.in_active_modal(node) {
            return None;
        }
        let mut current = tree.get_pod(node)?.parent;
        while let Some(id) = current {
            let pod = tree.get_pod(id)?;
            let widget = pod.widget.as_deref()?;
            if let Some(scroll) = widget.as_any().downcast_ref::<ScrollWidget>()
                && !scroll.style.disabled
                && scroll.scrollable()
                && let Some(bounds) = visible_bounds(tree, id)
            {
                let (position, start, end) = match scroll.axis() {
                    ScrollAxis::Horizontal => (point.x, bounds.x0, bounds.x1),
                    ScrollAxis::Vertical => (point.y, bounds.y0, bounds.y1),
                };
                let speed = scroll.logical_delta(
                    edge_scroll_speed(position as f32, start as f32, end as f32).clamp(-16., 16.),
                );
                if scroll.can_scroll_towards(speed) {
                    return Some((id, speed));
                }
            }
            if widget.is_overlay() {
                break;
            }
            current = pod.parent;
        }
        None
    }
}

impl TreeInner {
    pub(crate) fn selection_scroll_pending(&self) -> bool {
        self.text_selection.edge_scroll_target(self).is_some()
    }

    pub(crate) fn advance_selection_scroll(&mut self, now: Duration) -> bool {
        let Some((id, speed)) = self.text_selection.edge_scroll_target(self) else {
            return false;
        };
        let Some(point) = self
            .text_selection
            .drag
            .as_ref()
            .and_then(|drag| drag.edge.as_ref())
        else {
            return false;
        };
        let frames = (now.saturating_sub(point.last_tick).as_secs_f32() * 60.).min(3.);
        let Some(scroll) = self
            .pod_mut(id)
            .widget
            .as_deref_mut()
            .and_then(|widget| widget.as_any_mut().downcast_mut::<ScrollWidget>())
        else {
            return false;
        };
        if !scroll.scroll_to(scroll.offset() + speed * frames).handled {
            return false;
        }
        if let Some(point) = self
            .text_selection
            .drag
            .as_mut()
            .and_then(|drag| drag.edge.as_mut())
        {
            point.last_tick = now;
        }
        self.mark_dirty(id, DirtyFlags::LAYOUT | DirtyFlags::PAINT);
        true
    }

    pub(crate) fn retarget_selection_drag(&mut self) {
        let mut selection = std::mem::take(&mut self.text_selection);
        if let Some(point) = selection
            .drag
            .as_ref()
            .and_then(|drag| drag.edge.as_ref())
            .map(|point| point.position)
        {
            selection.extend_drag(self, point);
            selection.update_ranges(self);
        }
        self.text_selection = selection;
    }
}
