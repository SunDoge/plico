//! Choose a scroll or an axis-constrained drag from the original touch hit chain.
use super::*;

impl Adapter {
    /// MyGO ui/touch.go::draggableAlong walks the original hit chain
    /// inside-out. An overflowing descendant wins its axis for the whole pan.
    pub(super) fn draggable_along(
        &self,
        engine: &Engine,
        origin: Point,
        axis: usize,
    ) -> Option<Entity> {
        let scroll = self
            .touch_scroll_target(engine, origin, Some(axis))
            .map(|(id, _)| self.reverse[&id]);
        let hit = self.hit_surface(engine, origin)?;
        for owner in std::iter::successors(Some(hit), |&id| engine.parent(id)) {
            let node = engine.node(owner)?;
            if !self.modal_allows(engine, owner) {
                return None;
            }
            if !node.style.disabled
                && node
                    .style
                    .pointer_drag_axis
                    .is_some_and(|a| usize::from(a == plico::SplitAxis::Vertical) == axis)
            {
                return Some(owner);
            }
            if scroll == Some(owner) {
                return None;
            }
        }
        None
    }

    pub(super) fn take_draggable(
        &mut self,
        engine: &mut Engine,
        down: PointerEvent,
        at: Duration,
        point: Point,
        axis: usize,
    ) -> bool {
        let Some(owner) = self.draggable_along(engine, down.position, axis) else {
            return false;
        };
        if self.pressed != Some(owner) || engine.drag_contact_origin(owner).is_none() {
            engine.begin_drag_contact(owner, [down.position.x, down.position.y], at);
        }
        if self.pressed != Some(owner) {
            self.reset_activation_click();
            self.pressed = Some(owner);
            self.hovered = None;
            let fraction =
                self.pointer_fraction_at(engine, owner, down.position.x, down.position.y);
            engine.set_pointer_press(Some((owner, down.modifiers)), fraction);
        }
        self.pointer_position = Some((point.x, point.y));
        true
    }

    pub(in crate::adapter) fn defer_scroll_touch(
        &mut self,
        engine: &Engine,
        down: PointerEvent,
        target: Option<Entity>,
        caught: bool,
    ) -> bool {
        if self.gesture_pan.is_some()
            || down.properties.pointer_type != PointerType::Touch
            || !down.properties.primary
            || !down.position.x.is_finite()
            || !down.position.y.is_finite()
        {
            return false;
        }
        let scroller = self.touch_scroll_target(engine, down.position, None);
        if !caught {
            if target.is_some_and(|entity| {
                engine.node(entity).is_some_and(|node| {
                    matches!(node.kind, Kind::Slider | Kind::ValueControl)
                        || node.kind == Kind::TextInput
                            && !engine
                                .input(entity)
                                .is_some_and(|(buffer, _)| buffer.is_multiline())
                        || node.style.tracks_pointer_drag && node.style.pointer_drag_axis.is_none()
                        || node.style.table_column_control.is_some()
                })
            }) {
                return false;
            }

            let drag = target.and_then(|entity| {
                std::iter::successors(Some(entity), |&id| engine.parent(id)).find(|&id| {
                    self.modal_allows(engine, id)
                        && engine.node(id).is_some_and(|n| {
                            n.style.pointer_drag_axis.is_some() && !n.style.disabled
                        })
                })
            });
            if let Some(drag) = drag {
                let nested_scroll = scroller.is_some_and(|(port, _)| {
                    std::iter::successors(engine.parent(self.reverse[&port]), |&id| {
                        engine.parent(id)
                    })
                    .any(|id| id == drag)
                });
                if !nested_scroll {
                    self.axis_touch = Some(AxisTouch {
                        down,
                        at: engine.time().now,
                        modal: self.modal_root(),
                    });
                    return false;
                }
            } else if scroller.is_none() {
                return false;
            }
        }
        self.capture_scroll_touch(engine, down, target, caught, None);
        true
    }

    pub(in crate::adapter) fn defer_slider_touch(
        &mut self,
        engine: &Engine,
        down: PointerEvent,
    ) -> bool {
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
            && self
                .draggable_along(engine, down.position, 1 - axis)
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
}
