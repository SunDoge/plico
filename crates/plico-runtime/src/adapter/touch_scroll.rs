//! Touch gestures on scrollports, before their click and drag handling.
use super::*;
use plico_renderer::{Point, PointerEvent, PointerId, PointerType};

// MyGO ui/touch.go.
pub(super) const TOUCH_SLOP: f64 = 8.;
const PRESS_DELAY: Duration = Duration::from_millis(100);

pub(super) struct TouchScroll {
    pointer: PointerId,
    phase: Phase,
}

enum Phase {
    Waiting {
        down: PointerEvent,
        target: Option<Entity>,
        modal: Option<Entity>,
        press_at: Option<Duration>,
        caught: bool,
        slider_axis: Option<usize>,
    },
    Panning {
        target: Option<(NodeId, [bool; 2])>,
        last: Point,
    },
}

pub(super) enum TouchRoute {
    Pass,
    Consumed,
    Resume(PointerEvent),
}

fn dominant_axis(origin: Point, point: Point) -> usize {
    usize::from((point.y - origin.y).abs() >= (point.x - origin.x).abs())
}

impl Adapter {
    pub(crate) fn touch_pan_port(&self) -> Option<NodeId> {
        match self.touch_scroll.as_ref()?.phase {
            Phase::Panning {
                target: Some((port, _)),
                ..
            } => Some(port),
            _ => None,
        }
    }
    fn touch_scroll_target(
        &self,
        engine: &Engine,
        point: Point,
        axis: Option<usize>,
    ) -> Option<(NodeId, [bool; 2])> {
        let id = self.backend_id(self.hit_surface(engine, point)?)?;
        let mut cursor = self.placed_indices.get(&id).copied();
        while let Some(index) = cursor {
            let placed = &self.placed[index];
            let mut axes = placed.scroll.range.map(|range| range > 0.);
            axes[1] |= self.refresh_at(engine, placed.node_id).is_some();
            let entity = self.reverse[&placed.node_id];
            let input_disabled = self.input_scrollbar(placed.node_id).is_some()
                && engine.node(entity).is_some_and(|node| node.style.disabled);
            if !input_disabled
                && self.modal_allows(engine, entity)
                && axis.map_or(axes[0] || axes[1], |axis| axes[axis])
            {
                return Some((placed.node_id, axes));
            }
            cursor = placed
                .parent_node_id
                .and_then(|id| self.placed_indices.get(&id).copied());
        }
        None
    }

    pub(super) fn defer_scroll_touch(
        &mut self,
        engine: &Engine,
        down: PointerEvent,
        target: Option<Entity>,
        caught: bool,
    ) -> bool {
        if self.gesture_pan.is_some() {
            return false;
        }
        if down.properties.pointer_type == PointerType::Touch
            && down.properties.primary
            && !caught
            && let Some(axis) = target.and_then(|id| engine.node(id)?.style.pointer_drag_axis)
        {
            let axis = usize::from(axis == plico::SplitAxis::Vertical);
            if self
                .touch_scroll_target(engine, down.position, Some(1 - axis))
                .is_some()
            {
                self.axis_touch = Some((down, axis));
            }
            return false;
        }
        if down.properties.pointer_type != PointerType::Touch
            || !down.properties.primary
            || !down.position.x.is_finite()
            || !down.position.y.is_finite()
            || (!caught
                && (target.is_some_and(|entity| {
                    engine.node(entity).is_some_and(|node| {
                        matches!(node.kind, Kind::Slider | Kind::ValueControl)
                            || node.kind == Kind::TextInput
                                && !engine
                                    .input(entity)
                                    .is_some_and(|(buffer, _)| buffer.is_multiline())
                            || node.style.tracks_pointer_drag
                            || node.style.table_column_control.is_some()
                    })
                }) || self
                    .touch_scroll_target(engine, down.position, None)
                    .is_none()))
        {
            return false;
        }
        self.capture_scroll_touch(engine, down, target, caught, None);
        true
    }

    pub(super) fn defer_slider_touch(&mut self, engine: &Engine, down: PointerEvent) -> bool {
        if down.properties.pointer_type != PointerType::Touch
            || !down.properties.primary
            || down.phase != PointerPhase::Down
            || down.button != Some(PointerButton::Primary)
            || self.slider_drag.is_some()
        {
            return false;
        }
        let Some(slider) = self.slider_at(engine, down.position) else {
            return false;
        };
        let Some(range) = engine.node(slider).and_then(|node| node.numeric) else {
            return false;
        };
        let axis = usize::from(range.vertical);
        if self
            .touch_scroll_target(engine, down.position, Some(1 - axis))
            .is_none()
        {
            return false;
        }
        // Delay the value edit until motion commits to the track or the finger
        // lifts. A scroll starting on a thumb must not emit a value change.
        let hit = self.hit(engine, down.position.x, down.position.y);
        self.capture_scroll_touch(engine, down, hit, false, Some(axis));
        self.pointer_position = Some((down.position.x, down.position.y));
        true
    }

    fn capture_scroll_touch(
        &mut self,
        engine: &Engine,
        down: PointerEvent,
        target: Option<Entity>,
        caught: bool,
        slider_axis: Option<usize>,
    ) {
        let now = engine.time().now;
        self.touch_scroll_samples.clear();
        self.touch_scroll_samples.push(now, down.position);
        if self.scroll_elastic.is_some()
            && let Some((port, _)) = self.touch_scroll_target(engine, down.position, None)
        {
            self.catch_scroll_elastic(port);
        }
        self.touch_scroll = Some(TouchScroll {
            pointer: down.properties.id,
            phase: Phase::Waiting {
                down,
                target,
                modal: self.modal_root(),
                press_at: target
                    .filter(|_| !caught && slider_axis.is_none())
                    .map(|_| now.saturating_add(PRESS_DELAY)),
                caught,
                slider_axis,
            },
        });
        self.pressed = None;
        self.hovered = None;
    }

    pub(super) fn begin_touch_pan(
        &mut self,
        engine: &Engine,
        pointer: PointerId,
        origin: Point,
        point: Point,
    ) {
        let axis = dominant_axis(origin, point);
        let target = self.touch_scroll_target(engine, origin, Some(axis));
        if let Some((port, _)) = target {
            self.catch_scroll_elastic(port);
        }
        self.touch_scroll_samples.push(engine.time().now, point);
        self.touch_scroll = Some(TouchScroll {
            pointer,
            phase: Phase::Panning {
                target,
                last: point,
            },
        });
        self.pressed = None;
        self.hovered = None;
        self.reset_activation_click();
    }

    pub(crate) fn touch_press_deadline(&self) -> Option<Duration> {
        match self.touch_scroll.as_ref()?.phase {
            Phase::Waiting { press_at, .. } => press_at,
            Phase::Panning { .. } => None,
        }
    }

    pub(crate) fn advance_touch_press(&mut self, engine: &mut Engine) -> bool {
        let Some(TouchScroll {
            phase:
                Phase::Waiting {
                    target,
                    down,
                    modal,
                    press_at,
                    ..
                },
            ..
        }) = &mut self.touch_scroll
        else {
            return false;
        };
        if press_at.is_none_or(|at| at > engine.time().now) {
            return false;
        }
        *press_at = None;
        let (target, point, modal) = (*target, down.position, *modal);
        if target.is_none()
            || self.modal_root() != modal
            || self.hit(engine, point.x, point.y) != target
        {
            return false;
        }
        self.pressed = target;
        engine.set_pressed(target);
        true
    }

    pub(super) fn touch_scroll_event(
        &mut self,
        engine: &mut Engine,
        event: &UiEvent,
        declare: &mut bool,
    ) -> TouchRoute {
        if let Some((down, axis)) = self.axis_touch {
            match event {
                UiEvent::Pointer(p) if p.properties.id == down.properties.id => match p.phase {
                    PointerPhase::Move
                        if (p.position.x - down.position.x)
                            .hypot(p.position.y - down.position.y)
                            >= TOUCH_SLOP =>
                    {
                        self.axis_touch = None;
                        if dominant_axis(down.position, p.position) != axis
                            && self.pressed.is_some()
                        {
                            self.touch_scroll_samples.clear();
                            self.begin_touch_pan(
                                engine,
                                down.properties.id,
                                down.position,
                                p.position,
                            );
                            *declare = true;
                            return TouchRoute::Consumed;
                        }
                    }
                    PointerPhase::Up
                    | PointerPhase::Down
                    | PointerPhase::Leave
                    | PointerPhase::Cancel => self.axis_touch = None,
                    _ => {}
                },
                UiEvent::Focus(false) => self.axis_touch = None,
                _ => {}
            }
        }
        let Some(mut touch) = self.touch_scroll.take() else {
            return TouchRoute::Pass;
        };
        let UiEvent::Pointer(pointer) = event else {
            if matches!(event, UiEvent::Focus(false)) {
                self.pressed = None;
            } else if matches!(event, UiEvent::Key(key) if key.phase == KeyPhase::Down && key.key == "Escape")
            {
                self.pressed = None;
                self.release_scroll_elastic(None, engine.time().now);
                return TouchRoute::Consumed;
            } else {
                self.touch_scroll = Some(touch);
            }
            return TouchRoute::Pass;
        };
        *declare = false;
        if pointer.properties.id != touch.pointer {
            self.touch_scroll = Some(touch);
            return TouchRoute::Consumed;
        }
        let point = pointer.position;
        if !point.x.is_finite()
            || !point.y.is_finite()
            || matches!(pointer.phase, PointerPhase::Cancel | PointerPhase::Leave)
        {
            self.pressed = None;
            self.pointer_position = None;
            self.release_scroll_elastic(None, engine.time().now);
            return TouchRoute::Consumed;
        }
        self.pointer_position = Some((point.x, point.y));
        match pointer.phase {
            PointerPhase::Up => {
                self.pressed = None;
                let now = engine.time().now;
                let pan = match touch.phase {
                    Phase::Panning { target, .. } => target,
                    Phase::Waiting { .. } => None,
                };
                if pan.is_some() {
                    self.touch_scroll_samples.push(now, point);
                }
                if pointer.button == Some(PointerButton::Primary)
                    && let Some((port, _)) = pan
                {
                    *declare |= self.request_scroll_refresh(engine, port);
                }
                if self.release_scroll_elastic(pan.map(|(_, axes)| axes), now) {
                    return TouchRoute::Consumed;
                }
                match touch.phase {
                    Phase::Waiting {
                        down,
                        target,
                        modal,
                        caught: false,
                        ..
                    } if pointer.button == Some(PointerButton::Primary)
                        && (point.x - down.position.x).hypot(point.y - down.position.y)
                            < TOUCH_SLOP
                        && self.modal_root() == modal
                        && self.hit(engine, down.position.x, down.position.y) == target
                        && self.hit(engine, point.x, point.y) == target =>
                    {
                        return TouchRoute::Resume(down);
                    }
                    Phase::Panning {
                        target: Some((port, axes)),
                        ..
                    } if pointer.button == Some(PointerButton::Primary) => {
                        self.start_scroll_fling(port, axes, now);
                    }
                    _ => {}
                }
            }
            PointerPhase::Move | PointerPhase::Enter if pointer.buttons != 0 => {
                match &mut touch.phase {
                    Phase::Waiting {
                        down,
                        modal,
                        target,
                        slider_axis,
                        ..
                    } if (point.x - down.position.x).hypot(point.y - down.position.y)
                        >= TOUCH_SLOP =>
                    {
                        if self.modal_root() != *modal {
                            self.pressed = None;
                            self.release_scroll_elastic(None, engine.time().now);
                            return TouchRoute::Consumed;
                        }
                        if *slider_axis == Some(dominant_axis(down.position, point)) {
                            return if self.hit(engine, down.position.x, down.position.y) == *target
                            {
                                TouchRoute::Resume(*down)
                            } else {
                                TouchRoute::Consumed
                            };
                        }
                        self.begin_touch_pan(engine, touch.pointer, down.position, point);
                        return TouchRoute::Consumed;
                    }
                    Phase::Panning { target, last } => {
                        self.touch_scroll_samples.push(engine.time().now, point);
                        if let Some((port, axes)) = *target
                            && let Some(&index) = self.placed_indices.get(&port)
                            && self.modal_allows(engine, self.reverse[&port])
                        {
                            let mut delta = [last.x - point.x, last.y - point.y];
                            for (delta, enabled) in delta.iter_mut().zip(axes) {
                                *delta = if enabled {
                                    delta.clamp(-1.0e6, 1.0e6)
                                } else {
                                    0.
                                };
                            }
                            *declare =
                                self.drag_scroll_touch(engine, index, delta.map(|n| n as f32));
                        }
                        *last = point;
                    }
                    _ => {}
                }
                self.touch_scroll = Some(touch);
            }
            _ => {
                self.pressed = None;
                self.release_scroll_elastic(None, engine.time().now);
            }
        }
        TouchRoute::Consumed
    }
}
