//! Long-press arbitration between taps, panning and in-window drags.
use super::*;
use crate::adapter::touch_scroll::TOUCH_SLOP;

impl Adapter {
    /// Replay an unmoved finger as an ordinary tap on its original control.
    pub(in crate::adapter) fn take_collection_tap(
        &mut self,
        engine: &Engine,
        event: &UiEvent,
    ) -> Option<PointerEvent> {
        let UiEvent::Pointer(up) = event else {
            return None;
        };
        let drag = self.collection_drag?;
        let touch = drag.touch?;
        if drag.started
            || matches!(touch.phase, TouchPhase::NativeReady(_))
            || up.phase != PointerPhase::Up
            || up.button != Some(PointerButton::Primary)
            || up.properties.id != drag.pointer
            || !up.position.x.is_finite()
            || !up.position.y.is_finite()
            || !drag.is_enabled(engine)
            || !self.touch_source_is_current(engine, drag)
            || self.hit(engine, drag.origin.x, drag.origin.y) != touch.target
        {
            return None;
        }
        self.collection_drag = None;
        Some(touch.down)
    }

    pub(crate) fn collection_hold_deadline(&self) -> Option<Duration> {
        match self.collection_drag?.touch?.phase {
            TouchPhase::Holding { deadline, .. } => Some(deadline),
            TouchPhase::Ready | TouchPhase::NativeReady(_) => None,
        }
    }

    pub(crate) fn advance_collection_hold(&mut self, engine: &mut Engine) -> bool {
        let Some(mut drag) = self.collection_drag else {
            return false;
        };
        let Some(
            touch @ TouchDrag {
                phase: TouchPhase::Holding { deadline, point },
                ..
            },
        ) = drag.touch
        else {
            return false;
        };
        if engine.time().now < deadline {
            return false;
        }
        if !drag.is_enabled(engine) || !self.touch_source_is_current(engine, drag) {
            self.finish_collection_drag(engine, drag, None);
            return true;
        }
        let moved = (point.x - drag.origin.x).hypot(point.y - drag.origin.y) >= DRAG_START;
        drag.touch = Some(TouchDrag {
            phase: if moved && drag.kind == DragKind::Native {
                TouchPhase::NativeReady(point)
            } else {
                TouchPhase::Ready
            },
            ..touch
        });
        self.collection_drag = Some(drag);
        self.pressed = Some(drag.source);
        engine.set_pressed(self.pressed);
        self.reset_activation_click();
        if moved
            && drag.kind != DragKind::Native
            && self.begin_collection_drag(engine, drag)
            && drag.kind == DragKind::Reorder
            && drag.body.is_none()
        {
            let position = self.collection_position(engine, drag.owner, point);
            engine.queue_collection_event(drag.owner, CollectionEvent::ReorderMoved(position));
        }
        true
    }

    pub(crate) fn take_native_touch_drag(
        &mut self,
        engine: &mut Engine,
    ) -> Option<NativeDragRequest> {
        let drag = self.collection_drag?;
        let TouchPhase::NativeReady(point) = drag.touch?.phase else {
            return None;
        };
        if !drag.is_enabled(engine) || !self.touch_source_is_current(engine, drag) {
            self.finish_collection_drag(engine, drag, None);
            return None;
        }
        self.start_native_collection_drag(engine, drag, point)
    }

    pub(super) fn touch_source_is_current(&self, engine: &Engine, drag: CollectionDrag) -> bool {
        engine
            .node(drag.source)
            .is_some_and(|node| !node.style.disabled)
            && self.modal_allows(engine, drag.source)
            && self
                .backend_id(drag.source)
                .is_some_and(|id| self.visual_contains(id, drag.origin.x, drag.origin.y))
    }

    pub(super) fn collection_touch_move(
        &mut self,
        engine: &Engine,
        mut drag: CollectionDrag,
        point: Point,
        declare: &mut bool,
    ) -> bool {
        let Some(
            touch @ TouchDrag {
                phase: TouchPhase::Holding { deadline, .. },
                ..
            },
        ) = drag.touch
        else {
            return false;
        };
        *declare = false;
        self.pointer_position = Some((point.x, point.y));
        if (point.x - drag.origin.x).hypot(point.y - drag.origin.y) < TOUCH_SLOP {
            drag.touch = Some(TouchDrag {
                phase: TouchPhase::Holding { deadline, point },
                ..touch
            });
            self.collection_drag = Some(drag);
        } else {
            self.collection_drag = None;
            self.begin_touch_pan(engine, drag.pointer, drag.origin, point);
        }
        true
    }
}
