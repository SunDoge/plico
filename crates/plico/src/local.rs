use crate::Entity;
use std::{
    cell::{Cell, Ref, RefCell},
    rc::Rc,
};

#[derive(Clone, Hash, PartialEq, Eq)]
pub(crate) struct LocalKey {
    parent: Entity,
    scope: u64,
    namespace: u8,
    site: u64,
    name: Option<&'static str>,
}

/// A UI-thread-local handle to a stored value.
/// Keep handles within the declaration. Storage is released when its component
/// stops being declared; outstanding handles extend the value's lifetime only.
pub struct LocalState<T> {
    pub(crate) value: Rc<RefCell<T>>,
    pub(crate) changed: Rc<Cell<bool>>,
}
impl<T> Clone for LocalState<T> {
    fn clone(&self) -> Self {
        Self {
            value: Rc::clone(&self.value),
            changed: Rc::clone(&self.changed),
        }
    }
}
impl<T> LocalState<T> {
    /// Borrow without cloning the value. Drop the guard before calling `set`.
    pub fn read(&self) -> Ref<'_, T> {
        self.value.borrow()
    }
    /// Replace only when different, requesting a settle pass automatically.
    pub fn set(&self, value: T)
    where
        T: PartialEq,
    {
        let mut current = self.value.borrow_mut();
        if *current != value {
            *current = value;
            self.changed.set(true);
        }
    }

    /// Mutate a temporary copy and commit only a changed result. No clone on reads.
    pub fn update(&self, f: impl FnOnce(&mut T))
    where
        T: Clone + PartialEq,
    {
        let mut next = self.value.borrow().clone();
        f(&mut next);
        self.set(next);
    }
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.value.borrow().clone()
    }
}
