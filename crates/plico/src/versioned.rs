//! Explicit invalidation for application-owned values.
#[cfg(not(target_has_atomic = "64"))]
use portable_atomic::AtomicU64;
#[cfg(target_has_atomic = "64")]
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

/// An opaque, process-local dependency key. Compare for equality only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Revision(u64);

impl Revision {
    fn fresh() -> Self {
        // A replacement value must invalidate the same site even before its first edit.
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// Application state with an O(1) change key. Reads and revision checks are ordinary
/// borrows. Route all mutations through `update`, including interior mutations.
/// Updating does not schedule a frame.
pub struct Versioned<T> {
    value: T,
    revision: Revision,
}

impl<T> Versioned<T> {
    pub fn new(value: T) -> Self {
        Self {
            value,
            revision: Revision::fresh(),
        }
    }

    pub fn get(&self) -> &T {
        &self.value
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Always invalidate, even on a no-op or if the closure unwinds after a partial edit.
    pub fn update<R>(&mut self, edit: impl FnOnce(&mut T) -> R) -> R {
        self.revision = Revision::fresh();
        edit(&mut self.value)
    }
}

impl<T: Default> Default for Versioned<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}
