//! Input-rate drag samples shared by touch controls.
use super::{Engine, Entity};
use std::time::Duration;

/// Primary drag displacement and velocity in the layout axes of the control's parent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragContact {
    /// Logical pixels from the original press.
    pub delta: [f32; 2],
    /// Logical pixels per second, bounded to the runtime's fling speed.
    pub velocity: [f32; 2],
    pub dragged: bool,
}

#[derive(Clone, Copy, Default)]
struct Sample {
    delta: [f32; 2],
    at: Duration,
}

pub(super) struct DragHistory {
    origin: [f64; 2],
    samples: [Sample; 8],
    count: usize,
    contact: DragContact,
}

impl Engine {
    #[doc(hidden)]
    pub fn begin_drag_contact(&mut self, owner: Entity, origin: [f64; 2], at: Duration) {
        self.drag_contacts.insert(
            owner,
            DragHistory {
                origin,
                samples: [Sample { delta: [0.; 2], at }; 8],
                count: 1,
                contact: DragContact::default(),
            },
        );
    }

    #[doc(hidden)]
    pub fn drag_contact_origin(&self, owner: Entity) -> Option<[f64; 2]> {
        self.drag_contacts.get(&owner).map(|history| history.origin)
    }

    #[doc(hidden)]
    pub fn update_drag_contact(
        &mut self,
        owner: Entity,
        delta: [f32; 2],
        crossed_slop: bool,
    ) -> bool {
        let now = self.time().now;
        let Some(history) = self.drag_contacts.get_mut(&owner) else {
            return false;
        };
        let previous = history.contact;
        if delta != previous.delta {
            history.samples.rotate_right(1);
            history.samples[0] = Sample { at: now, delta };
            history.count = (history.count + 1).min(history.samples.len());
        }
        let newest = history.samples[0];
        let oldest = history.samples[..history.count]
            .iter()
            .take_while(|s| newest.at.saturating_sub(s.at) <= Duration::from_millis(100))
            .last()
            .unwrap_or(&newest);
        let dt = newest.at.saturating_sub(oldest.at).as_secs_f32();
        let mut velocity = [0.; 2];
        if dt > 0. && now.saturating_sub(newest.at) <= Duration::from_millis(50) {
            velocity = [
                (delta[0] - oldest.delta[0]) / dt,
                (delta[1] - oldest.delta[1]) / dt,
            ];
            let scale = (8000. / velocity[0].hypot(velocity[1])).min(1.);
            velocity = velocity.map(|v| v * scale);
        }
        history.contact = DragContact {
            delta,
            velocity,
            dragged: previous.dragged || crossed_slop,
        };
        let changed = previous != history.contact;
        if changed {
            self.bump_declaration_context();
        }
        changed
    }

    pub(crate) fn drag_contact(&self, owner: Entity) -> Option<DragContact> {
        self.drag_contacts
            .get(&owner)
            .map(|history| history.contact)
    }
}
