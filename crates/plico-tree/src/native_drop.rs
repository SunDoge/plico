use std::collections::{HashMap, HashSet};

use plico::{DropAcceptance, NativeDragEvent, NativeDragOffer, NativeDrop};
use plico_renderer::EventResponse;

use crate::{NodeId, tree::TreeInner, widgets::native_drop::DropWidget};

#[derive(Default)]
pub(crate) struct NativeDrops {
    pub(crate) targets: HashSet<NodeId>,
    offer: Option<NativeDragOffer>,
    hover: Option<NodeId>,
    pending: HashMap<i64, NodeId>,
    completed: HashMap<NodeId, Vec<NativeDrop>>,
}

impl NativeDrops {
    pub(crate) fn remove(&mut self, id: NodeId) {
        if self.targets.is_empty() || !self.targets.remove(&id) {
            return;
        }
        if self.hover == Some(id) {
            self.hover = None;
        }
        self.pending.retain(|_, target| *target != id);
        self.completed.remove(&id);
        if self.targets.is_empty() {
            self.offer = None;
        }
    }

    pub(crate) fn offer_for(&self, target: NodeId) -> Option<&NativeDragOffer> {
        self.offer.as_ref().filter(|_| self.hover == Some(target))
    }

    pub(crate) fn take_for(&mut self, target: NodeId) -> Vec<NativeDrop> {
        self.completed.remove(&target).unwrap_or_default()
    }
}

impl TreeInner {
    fn native_drop_at(
        &self,
        offer: &NativeDragOffer,
        final_drop: bool,
    ) -> Option<(NodeId, DropAcceptance)> {
        let [x, y] = offer.position?;
        let hit = self.hit_at(kurbo::Point::new(x, y), |id, widget, overlay| {
            // Paint-only siblings can extend over a drop target without taking input.
            (overlay.is_some() || widget.interactive() || widget.as_any().is::<DropWidget>())
                .then_some(id)
        })?;
        std::iter::successors(Some(hit), |&id| self.get_pod(id)?.parent).find_map(|id| {
            let target = self
                .get_pod(id)?
                .widget
                .as_deref()?
                .as_any()
                .downcast_ref::<DropWidget>()?;
            target
                .acceptance(offer, final_drop)
                .map(|acceptance| (id, acceptance))
        })
    }

    pub(crate) fn refresh_native_drop(&mut self) -> bool {
        let Some(offer) = self.native_drops.offer.as_ref() else {
            return false;
        };
        let target = self.native_drop_at(offer, false).map(|(id, _)| id);
        std::mem::replace(&mut self.native_drops.hover, target) != target
    }

    pub(crate) fn handle_native_drop(&mut self, event: NativeDragEvent) -> EventResponse {
        if self.native_drops.targets.is_empty() {
            return EventResponse::IGNORED;
        }
        let mut response = EventResponse::IGNORED;
        match event {
            NativeDragEvent::Hover(offer) => {
                let target = self.native_drop_at(&offer, false);
                let hover = target.as_ref().map(|(id, _)| *id);
                response.request_redraw = self.native_drops.hover != hover
                    || (hover.is_some() && self.native_drops.offer.as_ref() != Some(&offer));
                self.native_drops.hover = hover;
                self.native_drops.offer = Some(offer);
                response.native_drop =
                    Some(target.map_or_else(DropAcceptance::default, |(_, a)| a));
            }
            NativeDragEvent::Leave(id) => {
                response.request_redraw = self.clear_native_drop_hover(id);
            }
            NativeDragEvent::RequestDrop(offer) => {
                response.request_redraw = self.clear_native_drop_hover(offer.id);
                self.native_drops.pending.remove(&offer.id);
                let target = self.native_drop_at(&offer, true);
                response.native_drop = Some(if let Some((target, acceptance)) = target {
                    self.native_drops.pending.insert(offer.id, target);
                    acceptance
                } else {
                    DropAcceptance::default()
                });
            }
            NativeDragEvent::Drop { id, drop } => {
                response.request_redraw = self.clear_native_drop_hover(id);
                if let Some(target) = self.native_drops.pending.remove(&id)
                    && !self.is_inert(target)
                    && let Some(drop) = self
                        .get_pod(target)
                        .and_then(|pod| pod.widget.as_deref())
                        .and_then(|widget| widget.as_any().downcast_ref::<DropWidget>())
                        .and_then(|widget| widget.filter_drop(drop?))
                {
                    self.native_drops
                        .completed
                        .entry(target)
                        .or_default()
                        .push(drop);
                    response.request_redraw = true;
                    response.handled = true;
                }
                return response;
            }
            NativeDragEvent::Finished { .. } => {}
        }
        response.handled = response.request_redraw || response.native_drop.is_some();
        response
    }

    fn clear_native_drop_hover(&mut self, id: i64) -> bool {
        if self
            .native_drops
            .offer
            .as_ref()
            .is_some_and(|offer| offer.id == id)
        {
            self.native_drops.offer = None;
            return self.native_drops.hover.take().is_some();
        }
        false
    }
}
