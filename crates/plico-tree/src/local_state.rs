use std::any::Any;

use rustc_hash::FxHashMap;

use crate::key::{ChildIdentity, Key, NodeId};

#[derive(Default)]
pub(crate) struct LocalStates {
    by_parent: FxHashMap<NodeId, ParentSlots>,
    generation: u64,
}

enum ParentSlots {
    One(ChildIdentity, Slot),
    Many(FxHashMap<ChildIdentity, Slot>),
}

struct Slot {
    value: Option<Box<dyn Any>>,
    last_seen: u64,
    scope: Key,
}

impl Slot {
    fn new(identity: ChildIdentity, generation: u64) -> Self {
        Self {
            value: None,
            last_seen: generation.wrapping_sub(1),
            scope: Key::of(("local", identity)),
        }
    }
}

impl ParentSlots {
    fn get_or_insert(&mut self, identity: ChildIdentity, generation: u64) -> &mut Slot {
        if let Self::One(key, _) = self
            && *key != identity
        {
            let old = std::mem::replace(self, Self::Many(FxHashMap::default()));
            if let (Self::Many(slots), Self::One(key, slot)) = (&mut *self, old) {
                slots.insert(key, slot);
            }
        }
        match self {
            Self::One(_, slot) => slot,
            Self::Many(slots) => slots
                .entry(identity)
                .or_insert_with(|| Slot::new(identity, generation)),
        }
    }

    fn retain_seen(&mut self, generation: u64) -> bool {
        match self {
            Self::One(_, slot) => slot.last_seen == generation,
            Self::Many(slots) => {
                slots.retain(|_, slot| slot.last_seen == generation);
                !slots.is_empty()
            }
        }
    }
}

impl LocalStates {
    pub(crate) fn begin_declaration(&mut self) {
        self.generation = self.generation.wrapping_add(1);
    }

    pub(crate) fn take(
        &mut self,
        parent: NodeId,
        identity: ChildIdentity,
    ) -> Result<(Key, Option<Box<dyn Any>>), Key> {
        let generation = self.generation;
        let slot = self
            .by_parent
            .entry(parent)
            .or_insert_with(|| ParentSlots::One(identity, Slot::new(identity, generation)))
            .get_or_insert(identity, generation);
        if slot.last_seen == generation {
            return Err(slot.scope);
        }
        slot.last_seen = generation;
        Ok((slot.scope, slot.value.take()))
    }

    pub(crate) fn restore(&mut self, parent: NodeId, identity: ChildIdentity, value: Box<dyn Any>) {
        let slot = match self.by_parent.get_mut(&parent).unwrap() {
            ParentSlots::One(_, slot) => slot,
            ParentSlots::Many(slots) => slots.get_mut(&identity).unwrap(),
        };
        slot.value = Some(value);
    }

    // A memo hit never finishes its retained parent, so its slots stay mounted.
    pub(crate) fn finish_parent(&mut self, parent: NodeId) {
        if self.by_parent.is_empty() {
            return;
        }
        if let std::collections::hash_map::Entry::Occupied(mut entry) = self.by_parent.entry(parent)
            && !entry.get_mut().retain_seen(self.generation)
        {
            entry.remove();
        }
    }

    pub(crate) fn remove(&mut self, parent: NodeId) {
        self.by_parent.remove(&parent);
    }
}
