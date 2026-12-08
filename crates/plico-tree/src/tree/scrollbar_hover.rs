//! Track hover only along the current hit path and the viewports it leaves.

use kurbo::Point;

use super::TreeInner;
use crate::{DirtyFlags, NodeId, widgets::ScrollWidget};

impl TreeInner {
    pub(super) fn update_scrollbar_hover(&mut self, hit: Option<(NodeId, Point)>) -> bool {
        if !self.animate_scroll {
            return false;
        }
        let mut previous = std::mem::take(&mut self.scrollbar_hover);
        let mut next = std::mem::take(&mut self.scrollbar_hover_scratch);
        let mut changed = false;
        let mut hit = hit;
        while let Some((id, point)) = hit {
            let pod = self.pod(id);
            let parent = pod.parent;
            if pod
                .widget
                .as_deref()
                .is_some_and(|widget| widget.as_any().is::<ScrollWidget>())
            {
                let local = pod.event_point(point);
                changed |= self.update_scrollbar_port(id, Some(local));
                previous.retain(|&port| port != id);
                next.push(id);
            }
            hit = parent.map(|parent| (parent, point));
        }
        for id in previous.drain(..) {
            changed |= self.update_scrollbar_port(id, None);
        }
        self.scrollbar_hover = next;
        self.scrollbar_hover_scratch = previous;
        changed
    }

    fn update_scrollbar_port(&mut self, id: NodeId, point: Option<Point>) -> bool {
        let Some(pod) = self.get_pod(id) else {
            return false;
        };
        let bounds = pod.event_rect();
        let now = self.event_time;
        let changed = self
            .pod_mut(id)
            .widget
            .as_deref_mut()
            .and_then(|widget| widget.as_any_mut().downcast_mut::<ScrollWidget>())
            .is_some_and(|scroll| scroll.update_bar_hover(bounds, point, now));
        if changed {
            self.mark_dirty(id, DirtyFlags::PAINT);
        }
        changed
    }
}
