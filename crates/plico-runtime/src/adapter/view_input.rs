//! Route canvas input through the clipped/transformed hit path and keyboard focus.
use super::*;
use plico::ViewInput;
use plico_renderer::{Point, PointerButton, PointerId, PointerPhase, UiEvent};

#[derive(Default)]
pub(super) struct Routing {
    capture: Option<(Entity, PointerId, u32)>,
    hover: Option<Entity>,
}

impl Adapter {
    fn view_at(&self, engine: &Engine, point: Point) -> Option<Entity> {
        let hit = self.hit_surface(engine, point)?;
        std::iter::successors(Some(hit), |&e| engine.parent(e))
            .find(|&e| self.view_accepts(engine, e))
    }

    fn view_accepts(&self, engine: &Engine, e: Entity) -> bool {
        engine.has_view_handler(e)
            && engine.node(e).is_some_and(|n| !n.style.disabled)
            && self.modal_allows(engine, e)
    }

    fn local_view_point(&self, entity: Entity, p: Point) -> Option<[f32; 2]> {
        let id = self.backend_id(entity)?;
        let node = &self.placed[*self.placed_indices.get(&id)?];
        let point = self.layout_point(id, p.x, p.y)?;
        Some([point.x as f32 - node.rect[0], point.y as f32 - node.rect[1]])
    }

    pub(super) fn route_view_input(&mut self, engine: &Engine, event: &UiEvent) -> bool {
        if !engine.has_view_handlers() {
            self.view_input = Routing::default();
            return false;
        }
        match event {
            UiEvent::Key(key) => self
                .focused
                .filter(|&e| self.view_accepts(engine, e))
                .is_some_and(|e| engine.send_view_input(e, ViewInput::Key(key.clone()))),
            UiEvent::Focus(false) => {
                self.view_input.capture = None;
                false
            }
            UiEvent::Wheel(w) if w.delta_x.is_finite() && w.delta_y.is_finite() => {
                self.view_at(engine, w.position).is_some_and(|e| {
                    engine
                        .send_view_input(e, ViewInput::Wheel([w.delta_x as f32, w.delta_y as f32]))
                })
            }
            UiEvent::Pointer(p) => {
                if p.properties.pointer_type == plico_renderer::PointerType::Touch
                    && !p.properties.primary
                {
                    return false;
                }
                let id = p.properties.id;
                if let Some((owner, _, _)) = self.view_input.capture
                    && !self.view_accepts(engine, owner)
                {
                    engine.send_view_input(owner, ViewInput::PointerCancel);
                    self.view_input.capture = None;
                }
                let hit = (!matches!(p.phase, PointerPhase::Leave | PointerPhase::Cancel))
                    .then(|| self.view_at(engine, p.position))
                    .flatten();
                if self.view_input.hover != hit
                    && let Some(old) = self.view_input.hover
                    && let Some(point) = self.local_view_point(old, p.position)
                {
                    engine.send_view_input(old, ViewInput::PointerMove { point, over: false });
                }
                self.view_input.hover = hit;
                let capture = self
                    .view_input
                    .capture
                    .filter(|&(e, i, _)| i == id && self.view_accepts(engine, e));
                let Some(owner) = capture.map(|(e, _, _)| e).or(hit) else {
                    return false;
                };
                let Some(point) = self.local_view_point(owner, p.position) else {
                    return false;
                };
                let button = match p.button {
                    Some(PointerButton::Primary) => Some(0),
                    Some(PointerButton::Secondary) => Some(1),
                    Some(PointerButton::Auxiliary) => Some(2),
                    _ => None,
                };
                let bit = 1u32 << button.unwrap_or(3);
                let buttons = capture.map(|(_, _, b)| b).unwrap_or_default();
                let input = match p.phase {
                    PointerPhase::Down | PointerPhase::Up => ViewInput::PointerButton {
                        point,
                        button,
                        down: p.phase == PointerPhase::Down,
                    },
                    PointerPhase::Move | PointerPhase::Enter | PointerPhase::Leave => {
                        ViewInput::PointerMove {
                            point,
                            over: hit == Some(owner),
                        }
                    }
                    PointerPhase::Cancel => ViewInput::PointerCancel,
                };
                let consumed = engine.send_view_input(owner, input);
                if consumed {
                    self.pointer_position =
                        (!matches!(p.phase, PointerPhase::Leave | PointerPhase::Cancel))
                            .then_some((p.position.x, p.position.y));
                    self.hovered = hit;
                    if p.phase == PointerPhase::Down {
                        self.focused = Some(owner);
                        self.focus_visible = false;
                        self.view_input.capture = Some((owner, id, buttons | bit));
                    }
                }
                if capture.is_some() {
                    if p.phase == PointerPhase::Cancel {
                        self.view_input.capture = None;
                    }
                    if p.phase == PointerPhase::Up {
                        let held = buttons & !bit;
                        self.view_input.capture = (held != 0).then_some((owner, id, held));
                    }
                }
                consumed
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
