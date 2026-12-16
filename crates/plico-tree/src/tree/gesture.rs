//! Primary-pointer arbitration. Like MyGO's ui/touch.go, defer stealing
//! a press until movement identifies an axis, then cancel the pressed child.
use super::{EventResult, NodeId, PointerEvent, PointerPhase, TreeInner, UiEvent};

/// Direction a widget can claim when the pointer started on a descendant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GestureAxis {
    Horizontal,
    Vertical,
    Both,
}

#[derive(Default)]
pub(super) struct GestureArena {
    start: Option<(PointerEvent, std::time::Duration)>,
    candidates: Vec<Option<(NodeId, GestureAxis, f64)>>,
}

impl GestureArena {
    pub(super) fn clear(&mut self) {
        self.start = None;
        self.candidates.clear();
    }
}

impl TreeInner {
    pub(super) fn begin_gesture(&mut self, target: NodeId, down: &PointerEvent) {
        self.gestures.clear();
        let mut ancestor = self.pod(target).parent;
        while let Some(id) = ancestor {
            let pod = self.pod(id);
            ancestor = pod.parent;
            if let Some(widget) = pod.widget.as_deref()
                && pod.world_scale > 0.
                && let Some(axis) = widget.gesture_axis(down)
            {
                self.gestures.candidates.push(Some((
                    id,
                    axis,
                    widget.gesture_slop(down) * pod.world_scale,
                )));
            }
        }
        if !self.gestures.candidates.is_empty() {
            self.gestures.start = Some((*down, self.event_time));
        }
    }

    pub(super) fn gesture_move(&mut self, target: NodeId, ev: &PointerEvent) -> EventResult {
        let mut result = self.dispatch_to(target, &UiEvent::Pointer(*ev));
        let Some((down, at)) = self.gestures.start else {
            return result;
        };
        if down.properties.id != ev.properties.id || self.pressed != Some(target) {
            return result;
        }
        let dx = (ev.position.x - down.position.x).abs();
        let dy = (ev.position.y - down.position.y).abs();
        // The hit widget (e.g. a slider or text selection) gets first refusal.
        // Once accepted no ancestor may steal the sequence on a direction change.
        if result.handled {
            if dx.max(dy) >= 6. {
                self.gestures.clear();
            }
            return result;
        }
        let direction = if dx > dy {
            GestureAxis::Horizontal
        } else {
            GestureAxis::Vertical
        };
        let cancel = UiEvent::Pointer(PointerEvent {
            phase: PointerPhase::Cancel,
            ..*ev
        });
        // Arm lazily. A tap, orthogonal drag or losing ancestor never leaves
        // a recognizer waiting for an Up that will only reach the winner.
        for index in 0..self.gestures.candidates.len() {
            let Some((id, axis, slop)) = self.gestures.candidates[index] else {
                continue;
            };
            if !slop.is_finite()
                || (axis != GestureAxis::Both && axis != direction)
                || self.get_pod(id).is_none()
                || self.is_inert(id)
            {
                continue;
            }
            if dx.max(dy) < slop {
                return result;
            }
            self.observe_pointer_down(id, &down, at);
            let reply = self.dispatch_to(id, &UiEvent::Pointer(*ev));
            let accepted = reply.handled;
            result.merge(reply);
            if accepted {
                result.merge(self.dispatch_to(target, &cancel));
                self.gestures.clear();
                self.pressed = Some(id);
                self.mark_press_observers(target);
                self.mark_press_observers(id);
                result.request_paint = true;
                break;
            }
            self.gestures.candidates[index] = None;
            let rejected = self.dispatch_to(id, &cancel);
            result.request_rebuild |= rejected.request_rebuild;
            result.request_paint |= rejected.request_paint;
        }
        result
    }
}
