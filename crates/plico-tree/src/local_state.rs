use std::{any::Any, collections::HashMap};

use crate::key::{ChildIdentity, NodeId};

#[derive(Default)]
pub(crate) struct LocalStates {
    by_parent: HashMap<NodeId, HashMap<ChildIdentity, Slot>>,
    generation: u64,
}

#[derive(Default)]
struct Slot {
    value: Option<Box<dyn Any>>,
    last_seen: u64,
}

impl LocalStates {
    pub(crate) fn begin_declaration(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    pub(crate) fn take<T: 'static>(
        &mut self,
        parent: NodeId,
        identity: ChildIdentity,
        init: impl FnOnce() -> T,
    ) -> Box<T> {
        let slot = self
            .by_parent
            .entry(parent)
            .or_default()
            .entry(identity)
            .or_default();
        slot.last_seen = self.generation;
        slot.value
            .take()
            .and_then(|value| value.downcast().ok())
            .unwrap_or_else(|| Box::new(init()))
    }

    pub(crate) fn restore(&mut self, parent: NodeId, identity: ChildIdentity, value: Box<dyn Any>) {
        self.by_parent
            .get_mut(&parent)
            .unwrap()
            .get_mut(&identity)
            .unwrap()
            .value = Some(value);
    }

    // A memo hit never finishes its retained parent, so its slots stay mounted.
    pub(crate) fn finish_parent(&mut self, parent: NodeId) {
        if let Some(slots) = self.by_parent.get_mut(&parent) {
            slots.retain(|_, slot| slot.last_seen == self.generation);
            if slots.is_empty() {
                self.remove(parent);
            }
        }
    }

    pub(crate) fn remove(&mut self, parent: NodeId) {
        self.by_parent.remove(&parent);
    }
}
