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
    contacts: Vec<PointerEvent>,
    pub(super) captured: bool,
    start: Option<(PointerEvent, std::time::Duration)>,
    candidates: Vec<Option<(NodeId, GestureAxis, f64)>>,
}

impl GestureArena {
    pub(super) fn clear(&mut self) {
        self.contacts.clear();
        self.captured = false;
        self.stop_pans();
    }

    fn stop_pans(&mut self) {
        self.start = None;
        self.candidates.clear();
    }
}

impl TreeInner {
    pub(super) fn begin_gesture(&mut self, target: NodeId, down: &PointerEvent) {
        self.gestures.clear();
        if down.properties.pointer_type == plico_renderer::PointerType::Touch {
            self.gestures.contacts.push(*down);
        }
        let mut ancestor = self.pod(target).parent;
        while let Some(id) = ancestor {
            let pod = self.pod(id);
            ancestor = pod.parent;
            if let Some(widget) = pod.as_widget()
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
                self.gestures.stop_pans();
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
            let pod = self.pod_mut(id);
            let position = pod.event_point(down.position.into()).into();
            if let Some(widget) = pod.as_widget_mut() {
                widget.observe_pointer_down(&PointerEvent { position, ..down }, at);
            }
            let reply = self.dispatch_to(id, &UiEvent::Pointer(*ev));
            let accepted = reply.handled;
            result.merge(reply);
            if accepted {
                result.merge(self.dispatch_to(target, &cancel));
                self.gestures.stop_pans();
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

impl TreeInner {
    // Like MyGO ui/pinch.go, choose the innermost enabled handler. Capturing
    // the pair prevents the second finger from activating a child button.
    pub(super) fn pair_owner(&self, mut first: NodeId, second: NodeId) -> Option<NodeId> {
        loop {
            let pod = self.get_pod(first)?;
            if pod.as_widget().is_some_and(|w| w.accepts_multi_touch())
                && self.contains_node(first, second)
                && !self.is_inert(first)
            {
                return Some(first);
            }
            first = pod.parent?;
        }
    }

    pub(super) fn cancel_contacts(&mut self) -> EventResult {
        let mut result = EventResult::IGNORED;
        if let Some(owner) = self.pressed.take() {
            for i in 0..self.gestures.contacts.len() {
                let contact = self.gestures.contacts[i];
                result.merge(self.dispatch_to(
                    owner,
                    &UiEvent::Pointer(PointerEvent {
                        phase: PointerPhase::Cancel,
                        ..contact
                    }),
                ));
            }
            self.mark_press_observers(owner);
            result.request_paint = true;
        }
        self.gestures.clear();
        result
    }

    pub(super) fn route_contacts(&mut self, ev: &PointerEvent) -> Option<EventResult> {
        let index = self
            .gestures
            .contacts
            .iter()
            .position(|contact| contact.properties.id == ev.properties.id);
        if self.gestures.captured {
            let owner = self.pressed?;
            let Some(i) = index else {
                if ev.phase == PointerPhase::Down
                    && self.gestures.contacts.len() == 1
                    && self
                        .pod(owner)
                        .world_rect
                        .contains((ev.position.x, ev.position.y))
                {
                    self.gestures.contacts.push(*ev);
                    return Some(self.dispatch_to(owner, &UiEvent::Pointer(*ev)));
                }
                return Some(EventResult::IGNORED);
            };
            if ev.phase == PointerPhase::Cancel {
                return Some(self.cancel_contacts());
            }
            let mut result = self.dispatch_to(owner, &UiEvent::Pointer(*ev));
            if ev.phase == PointerPhase::Up {
                self.gestures.contacts.remove(i);
                if self.gestures.contacts.is_empty() {
                    self.gestures.clear();
                    self.pressed = None;
                    self.mark_press_observers(owner);
                    result.request_paint = true;
                }
            } else {
                self.gestures.contacts[i] = *ev;
            }
            return Some(result);
        }
        if ev.properties.primary {
            if let Some(i) = index
                && ev.phase == PointerPhase::Move
            {
                self.gestures.contacts[i] = *ev;
            }
            return None;
        }
        if ev.phase != PointerPhase::Down || index.is_some() {
            return Some(EventResult::IGNORED);
        }
        let Some(&first) = self.gestures.contacts.first() else {
            return Some(EventResult::IGNORED);
        };
        let Some(target) = self.pressed else {
            return Some(EventResult::IGNORED);
        };
        let pt = kurbo::Point::new(ev.position.x, ev.position.y);
        let Some(owner) = self
            .pointer_target(pt)
            .and_then(|id| self.pair_owner(target, id))
        else {
            return Some(EventResult::IGNORED);
        };
        self.gestures.stop_pans();
        self.gestures.captured = true;
        self.gestures.contacts.push(*ev);
        let mut result = EventResult::HANDLED;
        if owner != target {
            result.merge(self.dispatch_to(
                target,
                &UiEvent::Pointer(PointerEvent {
                    phase: PointerPhase::Cancel,
                    ..first
                }),
            ));
            self.pressed = Some(owner);
            self.mark_press_observers(target);
            self.mark_press_observers(owner);
            result.merge(self.dispatch_to(
                owner,
                &UiEvent::Pointer(PointerEvent {
                    phase: PointerPhase::Down,
                    ..first
                }),
            ));
            result.request_paint = true;
        }
        result.merge(self.dispatch_to(owner, &UiEvent::Pointer(*ev)));
        Some(result)
    }
}
