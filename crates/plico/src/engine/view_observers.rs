//! Threshold-based visibility notifications, following MyGO ui/motion.go.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct ViewObservation {
    amount: f32,
    margin: [f32; 4],
    pub(super) active: bool,
    visible: bool,
}

impl Engine {
    pub(crate) fn in_view(&self, id: Entity, amount: f32, margin: [f32; 4]) -> bool {
        assert!(
            amount.is_finite() && margin.iter().all(|v| v.is_finite()),
            "visibility query must be finite"
        );
        let amount = amount.clamp(0., 1.);
        let mut observers = self.view_observers.borrow_mut();
        let queries = observers.entry(id).or_default();
        if let Some(query) = queries
            .iter_mut()
            .find(|q| q.amount == amount && q.margin == margin)
        {
            query.active = true;
            return query.visible && !self.window_occluded();
        }
        queries.push(ViewObservation {
            amount,
            margin,
            active: true,
            visible: false,
        });
        false
    }

    /// Resolve only queries read by retained declarations. A change of geometry
    /// inside the same threshold does not schedule a new declaration.
    #[doc(hidden)]
    pub fn refresh_view_queries(
        &mut self,
        mut fraction: impl FnMut(Entity, [f32; 4]) -> f64,
    ) -> bool {
        let mut changed = false;
        self.view_observers.get_mut().retain(|&id, queries| {
            queries.retain(|q| q.active);
            let mut previous = None;
            for query in queries.iter_mut() {
                let covered = match previous {
                    Some((margin, value)) if margin == query.margin => value,
                    _ => {
                        let value = fraction(id, query.margin);
                        previous = Some((query.margin, value));
                        value
                    }
                };
                let next = covered > 0. && covered >= f64::from(query.amount) * (1. - 1e-5);
                changed |= next != query.visible;
                query.visible = next;
            }
            !queries.is_empty()
        });
        if changed {
            self.bump_declaration_context();
        }
        changed
    }
}
