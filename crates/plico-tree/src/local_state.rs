use std::any::Any;
use std::cell::{Cell, Ref, RefCell};
use std::collections::{HashMap, hash_map::Entry};
use std::marker::PhantomData;
use std::rc::Rc;

use crate::key::{ChildIdentity, NodeId};

struct StateCell<T> {
    value: RefCell<T>,
    dirty: Rc<Cell<bool>>,
}

/// Access to state owned by a mounted declaration. The handle can be used
/// alongside the declaration cursor and cannot escape the declaration.
///
/// ```compile_fail
/// use plico_tree::{State, Tree};
///
/// fn escape(tree: &mut Tree) {
///     let mut retained: Option<State<'static, u32>> = None;
///     tree.declare(|ui| retained = Some(ui.state(|| 0)));
/// }
/// ```
pub struct State<'frame, T> {
    cell: Rc<StateCell<T>>,
    frame: PhantomData<&'frame ()>,
}

impl<T> State<'_, T> {
    /// Read the value without cloning it or borrowing the declaration cursor.
    ///
    /// # Panics
    ///
    /// Panics if the value is currently being edited.
    pub fn read(&self) -> Ref<'_, T> {
        self.cell.value.borrow()
    }

    /// Read a small, copyable value.
    pub fn get(&self) -> T
    where
        T: Copy,
    {
        *self.read()
    }

    /// Replace the value and request another declaration if it changed.
    ///
    /// # Panics
    ///
    /// Panics if the value is currently borrowed.
    pub fn set(&self, next: T) -> bool
    where
        T: PartialEq,
    {
        self.edit(|value| {
            if *value == next {
                return false;
            }
            *value = next;
            true
        })
    }

    /// Mutate the value in place. Return true from the callback if it changed.
    ///
    /// # Panics
    ///
    /// Panics if the value is currently borrowed. Drop read guards before
    /// editing the same slot.
    pub fn edit(&self, edit: impl FnOnce(&mut T) -> bool) -> bool {
        let changed = edit(&mut self.cell.value.borrow_mut());
        if changed {
            self.cell.dirty.set(true);
        }
        changed
    }
}

#[derive(Default)]
pub(crate) struct LocalStates {
    by_parent: HashMap<NodeId, HashMap<ChildIdentity, Slot>>,
    dirty: Rc<Cell<bool>>,
}

struct Slot {
    cell: Rc<dyn Any>,
    active: bool,
}

impl LocalStates {
    pub(crate) fn begin(&mut self, parent: NodeId) {
        if let Some(slots) = self.by_parent.get_mut(&parent) {
            for slot in slots.values_mut() {
                slot.active = false;
            }
        }
    }

    pub(crate) fn finish(&mut self, parent: NodeId) {
        if let Some(slots) = self.by_parent.get_mut(&parent) {
            slots.retain(|_, slot| slot.active);
            if slots.is_empty() {
                self.remove(parent);
            }
        }
    }

    pub(crate) fn remove(&mut self, parent: NodeId) {
        self.by_parent.remove(&parent);
    }

    pub(crate) fn take_changed(&self) -> bool {
        self.dirty.replace(false)
    }

    fn get<T: 'static>(
        &mut self,
        parent: NodeId,
        identity: ChildIdentity,
        init: impl FnOnce() -> T,
    ) -> Rc<StateCell<T>> {
        let slots = self.by_parent.entry(parent).or_default();
        let slot = match slots.entry(identity) {
            Entry::Occupied(entry) if entry.get().cell.is::<StateCell<T>>() => entry.into_mut(),
            entry => entry
                .insert_entry(Slot {
                    cell: Rc::new(StateCell {
                        value: RefCell::new(init()),
                        dirty: Rc::clone(&self.dirty),
                    }),
                    active: true,
                })
                .into_mut(),
        };
        slot.active = true;
        Rc::clone(&slot.cell)
            .downcast::<StateCell<T>>()
            .unwrap_or_else(|_| unreachable!("local state type already checked"))
    }
}

impl<'frame> crate::Ui<'frame> {
    /// Retain state at this declaration site without adding a layout node.
    /// Use `#[component]` for stable call sites and business keys in lists.
    pub fn state<T: 'static>(&mut self, init: impl FnOnce() -> T) -> State<'frame, T> {
        let key = self.next_implicit_key();
        let identity = ChildIdentity::new(key, self.component);
        State {
            cell: self.tree.local_states.get(self.parent, identity, init),
            frame: PhantomData,
        }
    }
}
