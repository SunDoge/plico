//! Hit-tested gesture routing. MyGO ui/input.go and ui/touch.go (MIT, 2b2ff53d).
mod pinch;
use super::*;
pub(super) use pinch::Pinch;
use plico::GestureInput;
use plico_renderer::{GestureEvent, GesturePhase, Point, PointerEvent, PointerId, PointerType};

#[derive(Clone, Copy)]
pub(super) struct GesturePan {
    owner: Entity,
    pointer: PointerId,
    start: Point,
    previous: Point,
    moved: bool,
}

impl GesturePan {
    fn new(owner: Entity, pointer: PointerId, start: Point) -> Self {
        Self {
            owner,
            pointer,
            start,
            previous: start,
            moved: false,
        }
    }
}

impl Adapter {
    pub(super) fn gesture_point(&self, entity: Entity, window: Point) -> Option<[f32; 2]> {
        let id = self.backend_id(entity)?;
        let rect = self.placed[*self.placed_indices.get(&id)?].rect;
        let point = self.layout_point(id, window.x, window.y)?;
        Some([point.x as f32 - rect[0], point.y as f32 - rect[1]])
    }

    fn gesture_owner(&self, engine: &Engine, point: Point, scroll: bool) -> Option<Entity> {
        std::iter::successors(self.hit_surface(engine, point), |&id| engine.parent(id)).find(
            |&id| {
                engine.node(id).is_some_and(|n| {
                    !n.style.disabled
                        && n.style
                            .gesture_input
                            .is_some_and(|capture| !scroll || capture)
                }) && self.modal_allows(engine, id)
            },
        )
    }

    fn gesture_delta(&self, owner: Entity, from: Point, to: Point) -> Option<[f32; 2]> {
        let a = self.gesture_point(owner, from)?;
        let b = self.gesture_point(owner, to)?;
        let delta = [b[0] - a[0], b[1] - a[1]];
        (delta.iter().all(|d| d.is_finite()) && delta != [0.; 2]).then_some(delta)
    }

    fn scroll_gesture(&self, engine: &mut Engine, position: Point, dx: f64, dy: f64) -> bool {
        let Some(owner) = self.gesture_owner(engine, position, true) else {
            return false;
        };
        let to = Point {
            x: position.x + dx,
            y: position.y + dy,
        };
        let Some(delta) = self.gesture_delta(owner, position, to) else {
            return false;
        };
        engine.queue_gesture(owner, GestureInput::Pan { delta });
        true
    }

    pub(super) fn route_gesture(&mut self, engine: &mut Engine, event: &UiEvent) -> bool {
        if !engine.has_gesture_inputs() {
            self.gesture_pan = None;
            self.touch_pinch = None;
            return false;
        }
        let input = match *event {
            UiEvent::Wheel(w) if w.delta_x.is_finite() && w.delta_y.is_finite() => {
                return self.scroll_gesture(engine, w.position, w.delta_x, w.delta_y);
            }
            UiEvent::Pointer(p)
                if p.properties.pointer_type == PointerType::Touch
                    && p.position.x.is_finite()
                    && p.position.y.is_finite() =>
            {
                return self.raw_pinch(engine, p)
                    || p.properties.primary && self.touch_gesture_pan(engine, p);
            }
            UiEvent::Focus(false) => {
                self.gesture_pan = None;
                self.touch_pinch = None;
                return false;
            }
            UiEvent::Gesture(input) => input,
            _ => return false,
        };
        // Hosts may deliver both raw contacts and interpreted gestures for one pinch.
        if self.touch_pinch.is_some_and(Pinch::active) {
            return true;
        }
        let explicit = match input {
            GestureEvent::Pinch { position, .. } => position,
            _ => None,
        };
        let Some(position) =
            explicit.or_else(|| self.pointer_position.map(|(x, y)| Point { x, y }))
        else {
            return false;
        };
        if let GestureEvent::Pan {
            delta_x,
            delta_y,
            phase,
        } = input
        {
            return phase != GesturePhase::Cancelled
                && self.scroll_gesture(engine, position, -delta_x, -delta_y);
        }
        let Some(owner) = self.gesture_owner(engine, position, false) else {
            return false;
        };
        let Some(point) = self.gesture_point(owner, position) else {
            return false;
        };
        let input = match input {
            GestureEvent::Pinch { delta, phase, .. }
                if phase != GesturePhase::Cancelled && delta != 0. =>
            {
                let scale = (1. + delta) as f32;
                if !scale.is_finite() || scale <= 0. {
                    return false;
                }
                GestureInput::Zoom {
                    point,
                    scale,
                    rotation: 0.,
                }
            }
            GestureEvent::Rotation { delta, phase }
                if phase != GesturePhase::Cancelled && delta.is_finite() && delta != 0. =>
            {
                let rotation = -delta.to_radians() as f32;
                if !rotation.is_finite() {
                    return false;
                }
                GestureInput::Zoom {
                    point,
                    rotation,
                    scale: 1.,
                }
            }
            GestureEvent::DoubleTap => GestureInput::DoubleTap { point },
            _ => return false,
        };
        engine.queue_gesture(owner, input);
        true
    }

    fn touch_gesture_pan(&mut self, engine: &mut Engine, p: PointerEvent) -> bool {
        if p.phase == PointerPhase::Down {
            self.gesture_pan = self
                .gesture_owner(engine, p.position, true)
                .map(|owner| GesturePan::new(owner, p.properties.id, p.position));
            return false;
        }
        let Some(mut drag) = self.gesture_pan.filter(|d| d.pointer == p.properties.id) else {
            return false;
        };
        if !self.modal_allows(engine, drag.owner)
            || engine
                .node(drag.owner)
                .is_none_or(|n| n.style.disabled || n.style.gesture_input != Some(true))
        {
            self.gesture_pan = None;
            return false;
        }
        let ended = matches!(
            p.phase,
            PointerPhase::Up | PointerPhase::Cancel | PointerPhase::Leave
        );
        if !matches!(p.phase, PointerPhase::Cancel | PointerPhase::Leave) {
            drag.moved |= (p.position.x - drag.start.x).hypot(p.position.y - drag.start.y) >= 4.;
            if drag.moved {
                if let Some(delta) = self.gesture_delta(drag.owner, p.position, drag.previous) {
                    engine.queue_gesture(drag.owner, GestureInput::Pan { delta });
                }
                drag.previous = p.position;
                self.pointer_position = Some((p.position.x, p.position.y));
                self.pressed = None;
                self.reset_activation_click();
            }
        }
        if drag.moved && matches!(p.phase, PointerPhase::Cancel | PointerPhase::Leave) {
            self.pointer_position = None;
        }
        self.gesture_pan = (!ended).then_some(drag);
        drag.moved
    }
}
