//! Sample live scroll offsets and update placement before painting.
use std::time::Duration;

use super::{Tree, TreeInner};
use crate::{DirtyFlags, EventResult, NodeId, widgets::ScrollWidget};
use plico_renderer::UiEvent;

impl TreeInner {
    pub(crate) fn wheel_motion_pending(&self) -> bool {
        self.wheel_motions
            .iter()
            .copied()
            .any(|id| self.is_wheel_moving(id))
    }

    pub(super) fn is_wheel_moving(&self, id: NodeId) -> bool {
        self.get_pod(id)
            .and_then(|pod| pod.widget.as_deref())
            .and_then(|widget| widget.as_any().downcast_ref::<ScrollWidget>())
            .is_some_and(ScrollWidget::wheel_motion_pending)
    }

    pub(crate) fn snap_deadline(&self) -> Option<Duration> {
        self.wheel_motions
            .iter()
            .filter_map(|&id| {
                self.get_pod(id)?
                    .widget
                    .as_deref()?
                    .as_any()
                    .downcast_ref::<ScrollWidget>()?
                    .wheel_snap_deadline()
            })
            .min()
    }

    pub(super) fn sample_wheel_motions(&mut self, now: Duration) -> bool {
        if self.wheel_motions.is_empty() {
            return false;
        }
        let reduced_motion = self.display_preferences.reduce_motion;
        let mut active = std::mem::take(&mut self.wheel_motions);
        let mut moved = false;
        active.retain(|&id| {
            let Some(mut widget) = self.pod_mut(id).widget.take() else {
                return false;
            };
            let scroll = widget.as_any_mut().downcast_mut::<ScrollWidget>().unwrap();
            let result = scroll.sample_wheel_motion(now, self.presentation_lead, reduced_motion);
            if result.request_layout {
                scroll.move_content(self, id);
                self.placement_roots.insert(id);
                moved = true;
            }
            let pending = scroll.scroll_motion_scheduled();
            self.pod_mut(id).widget = Some(widget);
            if result.request_paint {
                self.mark_dirty(id, DirtyFlags::PAINT);
            }
            self.layout_needs_rebuild |= result.request_rebuild;
            pending
        });
        self.wheel_motions = active;
        moved
    }
}

impl Tree {
    pub(super) fn dispatch_scroll_key(&mut self, event: &UiEvent) -> Option<EventResult> {
        let UiEvent::Key(key) = event else {
            return None;
        };
        if key.phase != plico_renderer::KeyPhase::Down
            || !key.modifiers.is_empty()
            || !matches!(
                key.key.as_str(),
                "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "PageUp" | "PageDown"
            )
        {
            return None;
        }
        let mut node = self.inner.focused.or_else(|| {
            self.inner
                .pointer_position
                .and_then(|point| self.inner.pointer_target(point))
        });
        while let Some(id) = node {
            let pod = self.inner.pod(id);
            if pod
                .widget
                .as_deref()
                .is_some_and(|widget| widget.as_any().is::<ScrollWidget>())
            {
                let reply = self.inner.dispatch_to(id, event);
                if reply.handled {
                    self.needs_rebuild |= reply.request_rebuild;
                    self.needs_paint |= reply.request_layout || reply.request_paint;
                    return Some(reply);
                }
            }
            node = self.inner.pod(id).parent;
        }
        None
    }
}
