//! Two-contact gesture fallback for hosts delivering raw touch input.
use super::*;

#[derive(Clone, Copy)]
struct Contact {
    id: PointerId,
    point: Point,
}

#[derive(Clone, Copy)]
pub(in crate::adapter) struct Pinch {
    owner: Entity,
    first: Contact,
    second: Option<Contact>,
}

impl Pinch {
    pub(super) fn active(self) -> bool {
        self.second.is_some()
    }
}

impl Adapter {
    pub(super) fn raw_pinch(&mut self, engine: &mut Engine, p: PointerEvent) -> bool {
        let contact = Contact {
            id: p.properties.id,
            point: p.position,
        };
        if p.phase == PointerPhase::Down && p.properties.primary {
            self.touch_pinch = self
                .gesture_owner(engine, p.position, false)
                .map(|owner| Pinch {
                    owner,
                    first: contact,
                    second: None,
                });
            return false;
        }
        let Some(mut pinch) = self.touch_pinch else {
            return false;
        };
        if !self.modal_allows(engine, pinch.owner)
            || engine
                .node(pinch.owner)
                .is_none_or(|n| n.style.gesture_input.is_none() || n.style.disabled)
        {
            self.touch_pinch = None;
            return false;
        }
        if p.phase == PointerPhase::Down
            && !p.properties.primary
            && pinch.second.is_none()
            && self.gesture_owner(engine, p.position, false) == Some(pinch.owner)
        {
            pinch.second = Some(contact);
            self.touch_pinch = Some(pinch);
            self.gesture_pan = None;
            self.touch_scroll = None;
            self.axis_touch = None;
            self.scroll_fling = None;
            self.release_scroll_elastic(None, engine.time().now);
            self.pressed = None;
            self.reset_activation_click();
            return true;
        }
        let ended = matches!(
            p.phase,
            PointerPhase::Up | PointerPhase::Leave | PointerPhase::Cancel
        );
        let Some(second) = pinch.second else {
            if contact.id == pinch.first.id {
                pinch.first = contact;
                self.touch_pinch = (!ended).then_some(pinch);
            }
            return false;
        };
        if contact.id != pinch.first.id && contact.id != second.id {
            return true;
        }
        if ended {
            self.gesture_pan = None;
            self.touch_pinch = None;
            self.pressed = None;
            if contact.id == second.id && p.phase == PointerPhase::Up {
                pinch.second = None;
                self.touch_pinch = Some(pinch);
                if engine
                    .node(pinch.owner)
                    .is_some_and(|n| n.style.gesture_input == Some(true))
                {
                    self.gesture_pan = Some(GesturePan::new(
                        pinch.owner,
                        pinch.first.id,
                        pinch.first.point,
                    ));
                }
            }
            return true;
        }
        let geometry = |a: Point, b: Point| {
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            (
                Point {
                    x: a.x + dx / 2.,
                    y: a.y + dy / 2.,
                },
                dx.hypot(dy),
                dy.atan2(dx),
            )
        };
        let (previous, old_span, old_angle) = geometry(pinch.first.point, second.point);
        let (a, b) = if p.properties.id == pinch.first.id {
            (contact, second)
        } else {
            (pinch.first, contact)
        };
        pinch.first = a;
        pinch.second = Some(b);
        self.touch_pinch = Some(pinch);
        let (center, span, angle) = geometry(a.point, b.point);
        self.pointer_position = Some((center.x, center.y));
        let Some(point) = self.gesture_point(pinch.owner, center) else {
            return true;
        };
        if engine
            .node(pinch.owner)
            .is_some_and(|n| n.style.gesture_input == Some(true))
            && let Some(delta) = self.gesture_delta(pinch.owner, center, previous)
        {
            engine.queue_gesture(pinch.owner, GestureInput::Pan { delta });
        }
        if old_span > 0. && span > 0. {
            let scale = (span / old_span) as f32;
            // Window Y grows downwards; positive angle is clockwise.
            let delta = angle - old_angle;
            let rotation = delta.sin().atan2(delta.cos()) as f32;
            if scale.is_finite() && scale > 0. && (scale != 1. || rotation != 0.) {
                engine.queue_gesture(
                    pinch.owner,
                    GestureInput::Zoom {
                        point,
                        scale,
                        rotation,
                    },
                );
            }
        }
        true
    }
}
