//! Pointer capture and keyboard movement of a pane divider.
use super::*;
use plico::SplitAxis;
use plico_renderer::{Point, PointerEvent, PointerId};

#[derive(Clone, Copy)]
pub(super) struct SplitDrag {
    entity: Entity,
    pointer: PointerId,
    axis: SplitAxis,
    origin: f64,
    position: f64,
    moved: bool,
}

impl Adapter {
    fn split_coordinate(
        &self,
        engine: &Engine,
        entity: Entity,
        axis: SplitAxis,
        point: Point,
    ) -> Option<f64> {
        let owner = self.backend_id(engine.parent(entity)?)?;
        let local = self.layout_point(owner, point.x, point.y)?;
        Some(match axis {
            SplitAxis::Vertical => local.y,
            SplitAxis::Horizontal
                if engine.node(entity)?.style.layout.direction == plico::Direction::Rtl =>
            {
                -local.x
            }
            SplitAxis::Horizontal => local.x,
        })
    }

    pub(super) fn split_event(&mut self, engine: &mut Engine, event: &UiEvent) -> bool {
        match event {
            UiEvent::Focus(false) => {
                self.split_drag = None;
                false
            }
            UiEvent::Key(key) if key.phase == KeyPhase::Down && key.modifiers.is_empty() => {
                self.split_key(engine, key.key.as_str())
            }
            UiEvent::Pointer(pointer) => self.split_pointer(engine, *pointer),
            _ => false,
        }
    }

    fn split_key(&mut self, engine: &mut Engine, key: &str) -> bool {
        let Some(entity) = self
            .focused
            .filter(|&entity| self.modal_allows(engine, entity))
        else {
            return false;
        };
        let Some(node) = engine.node(entity).filter(|node| !node.style.disabled) else {
            return false;
        };
        let (Some(axis), Some(range)) = (node.style.split_axis, node.numeric) else {
            return false;
        };
        let rtl = node.style.layout.direction == plico::Direction::Rtl;
        let increment = axis.step(engine.theme().metrics);
        let current = engine.pending_value(entity).unwrap_or(range.value);
        let next = match (axis, key) {
            (SplitAxis::Horizontal, "ArrowRight") => {
                current + if rtl { -increment } else { increment }
            }
            (SplitAxis::Horizontal, "ArrowLeft") => {
                current + if rtl { increment } else { -increment }
            }
            (SplitAxis::Vertical, "ArrowDown") => current + increment,
            (SplitAxis::Vertical, "ArrowUp") => current - increment,
            (_, "Home") => range.min,
            (_, "End") => range.max,
            _ => return false,
        };
        self.focus_visible = true;
        engine.queue_value(entity, range.normalize(next));
        true
    }

    fn split_pointer(&mut self, engine: &mut Engine, point: PointerEvent) -> bool {
        if !point.position.x.is_finite() || !point.position.y.is_finite() {
            return false;
        }
        if point.phase == PointerPhase::Down && point.button == Some(PointerButton::Primary) {
            let Some(entity) = self.hit(engine, point.position.x, point.position.y) else {
                return false;
            };
            let Some((axis, range)) = engine
                .node(entity)
                .and_then(|node| node.style.split_axis.zip(node.numeric))
            else {
                return false;
            };
            let Some(origin) = self.split_coordinate(engine, entity, axis, point.position) else {
                return false;
            };
            if let Some((buffer, _)) = self
                .focused
                .filter(|&old| old != entity)
                .and_then(|old| engine.input(old))
            {
                buffer.edit(plico::InputEdit::ClearPreedit);
            }
            self.split_drag = Some(SplitDrag {
                entity,
                pointer: point.properties.id,
                axis,
                origin,
                position: range.value,
                moved: false,
            });
            self.focused = Some(entity);
            self.focus_visible = false;
            self.pressed = Some(entity);
            self.hovered = Some(entity);
            self.pointer_position = Some((point.position.x, point.position.y));
            return true;
        }

        let Some(mut drag) = self
            .split_drag
            .filter(|drag| drag.pointer == point.properties.id)
        else {
            return false;
        };
        let entity = drag.entity;
        let range = engine
            .node(entity)
            .filter(|node| node.style.split_axis == Some(drag.axis) && !node.style.disabled)
            .and_then(|node| node.numeric);
        let Some(range) = range.filter(|_| self.modal_allows(engine, entity)) else {
            self.clear_split_drag();
            return false;
        };
        match point.phase {
            PointerPhase::Cancel => self.clear_split_drag(),
            PointerPhase::Leave => {
                self.pointer_position = None;
                self.hovered = None;
            }
            PointerPhase::Move | PointerPhase::Enter if point.buttons == 0 => {
                self.clear_split_drag()
            }
            PointerPhase::Move | PointerPhase::Enter | PointerPhase::Up
                if point.phase != PointerPhase::Up
                    || point.button == Some(PointerButton::Primary) =>
            {
                self.pointer_position = Some((point.position.x, point.position.y));
                self.hovered = self.hit(engine, point.position.x, point.position.y);
                if let Some(position) =
                    self.split_coordinate(engine, entity, drag.axis, point.position)
                {
                    drag.moved |= position != drag.origin;
                    if drag.moved {
                        let desired = range.normalize(drag.position + position - drag.origin);
                        if desired != engine.pending_value(entity).unwrap_or(range.value) {
                            engine.queue_value(entity, desired);
                        }
                    }
                }
                if point.phase == PointerPhase::Up {
                    self.split_drag = None;
                    if drag.moved {
                        self.clear_split_drag();
                    } else {
                        self.activate_pointer_release(engine, self.hovered, point);
                    }
                } else {
                    self.split_drag = Some(drag);
                }
            }
            _ => return false,
        }
        true
    }

    fn clear_split_drag(&mut self) {
        self.split_drag = None;
        self.pressed = None;
        self.reset_activation_click();
    }

    pub(super) fn split_cursor(&self, engine: &Engine) -> Option<CursorStyle> {
        let axis = if let Some(drag) = self.split_drag {
            drag.axis
        } else {
            engine.node(self.hovered?)?.style.split_axis?
        };
        Some(match axis {
            SplitAxis::Horizontal => CursorStyle::EwResize,
            SplitAxis::Vertical => CursorStyle::NsResize,
        })
    }
}
