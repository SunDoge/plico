use super::*;
use plico::{DropAcceptance, NativeDragEvent, NativeDragOffer};
use plico_renderer::Point;

impl Adapter {
    fn native_drag_target(
        &self,
        engine: &Engine,
        offer: &NativeDragOffer,
        final_action: Option<plico::DropAction>,
    ) -> Option<(Entity, DropAcceptance)> {
        let [x, y] = offer.position?;
        let hit = self.hit_surface(engine, Point { x, y })?;
        std::iter::successors(Some(hit), |&entity| engine.parent(entity)).find_map(|entity| {
            if self.modal_allows(engine, entity)
                && engine.node(entity).is_some_and(|node| !node.style.disabled)
            {
                engine
                    .native_drop_formats(entity, offer)
                    .filter(|acceptance| {
                        final_action.is_none_or(|action| acceptance.actions.contains(&action))
                    })
                    .map(|acceptance| (entity, acceptance))
            } else {
                None
            }
        })
    }

    pub(crate) fn retarget_native_drag(&mut self, engine: &mut Engine) -> bool {
        let Some(offer) = &self.native_drag else {
            return false;
        };
        let over = self
            .native_drag_target(engine, offer, None)
            .map(|(entity, _)| (entity, offer.clone()));
        engine.set_native_drag_over(over)
    }

    pub(super) fn native_drag_event(
        &mut self,
        engine: &mut Engine,
        event: NativeDragEvent,
    ) -> EventResponse {
        let redraw;
        let mut native_drop = None;
        match event {
            NativeDragEvent::Hover(offer) => {
                let managed = engine.has_native_drop_targets();
                let target = self.native_drag_target(engine, &offer, None);
                let over = target.as_ref().map(|(entity, _)| (*entity, offer.clone()));
                redraw = engine.set_native_drag_over(over);
                self.native_drag = Some(offer);
                if managed {
                    native_drop =
                        Some(target.map(|(_, acceptance)| acceptance).unwrap_or_default());
                }
            }
            NativeDragEvent::Leave(id) => {
                if self
                    .native_drag
                    .as_ref()
                    .is_some_and(|offer| offer.id == id)
                {
                    self.native_drag = None;
                    redraw = engine.set_native_drag_over(None);
                } else {
                    redraw = false;
                }
            }
            NativeDragEvent::RequestDrop(offer) => {
                self.native_drag = None;
                redraw = engine.set_native_drag_over(None);
                if engine.has_native_drop_targets() {
                    native_drop = Some(
                        match self.native_drag_target(engine, &offer, offer.proposed_action) {
                            Some((entity, acceptance)) => {
                                engine.reserve_native_drop(offer.id, entity);
                                acceptance
                            }
                            None => DropAcceptance::default(),
                        },
                    );
                }
            }
            NativeDragEvent::Drop { id, drop } => {
                redraw = engine.complete_native_drop(id, drop);
            }
            NativeDragEvent::Finished { id, outcome } => {
                redraw = engine.finish_native_drag(id, outcome);
            }
        }
        EventResponse {
            handled: redraw || native_drop.is_some(),
            request_redraw: redraw,
            native_drop,
            ..EventResponse::IGNORED
        }
    }
}
