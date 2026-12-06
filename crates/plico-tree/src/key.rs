//! Stable node identity and arena handle types.

use std::hash::{Hash, Hasher};
use std::panic::Location;

/// Opaque index of a retained widget node inside [`crate::Tree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(pub(crate) usize);

impl NodeId {
    /// Raw slot index, useful for diagnostics and accessibility node IDs.
    #[inline]
    pub const fn raw(self) -> usize {
        self.0
    }
}

/// Child matching key within a parent container.
///
/// Uses bit 0 to separate positional keys (0) from caller/explicit hash keys (1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(pub(crate) u64);

impl Key {
    /// Positional fallback key for unkeyed children.
    #[inline]
    pub const fn pos(index: usize) -> Self {
        Self((index as u64) << 1)
    }

    /// Zero-macro call-site identity derived from `#[track_caller]`.
    #[inline]
    pub fn caller(loc: &'static Location<'static>) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        loc.file().hash(&mut h);
        loc.line().hash(&mut h);
        loc.column().hash(&mut h);
        Self((h.finish() << 1) | 1)
    }

    /// Explicit business key for dynamic lists.
    #[inline]
    pub fn of<T: Hash>(value: T) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        value.hash(&mut h);
        Self((h.finish() << 1) | 1)
    }
}
