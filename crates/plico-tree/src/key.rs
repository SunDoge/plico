//! Stable node identity and arena handle types.

use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU32, Ordering};

/// Deterministic namespace hash used by downstream component expansions.
#[doc(hidden)]
pub const fn component_site(namespace: &str, site: u32) -> u64 {
    let bytes = namespace.as_bytes();
    let mut hash = 0xcbf29ce484222325u64;
    let mut i = 0;
    while i < bytes.len() {
        hash = (hash ^ bytes[i] as u64).wrapping_mul(0x100000001b3);
        i += 1;
    }
    (hash ^ site as u64).wrapping_mul(0x100000001b3)
}

/// Identity of one mounted widget. Use its business [`Key`] to match declarations
/// across frames. Remounting a widget creates a new identity even if it keeps its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(NonZeroU64);

impl NodeId {
    pub(crate) fn allocate(slot: usize) -> Self {
        // Keep the top two bits clear for AccessKit's synthetic text nodes.
        const GENERATION_LIMIT: u32 = 1 << 30;
        static NEXT_GENERATION: AtomicU32 = AtomicU32::new(1);

        let slot = u32::try_from(slot).expect("widget arena exceeded 32-bit slot capacity");
        // Generations are also unique across trees, so a foreign handle cannot
        // resolve in another window reusing the same arena slot.
        let generation = NEXT_GENERATION
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                (value < GENERATION_LIMIT).then_some(value + 1)
            })
            .expect("widget identity space exhausted");
        Self(NonZeroU64::new((u64::from(generation) << 32) | u64::from(slot)).unwrap())
    }

    #[inline]
    pub(crate) const fn slot(self) -> usize {
        self.0.get() as u32 as usize
    }

    pub(crate) const fn from_raw(raw: u64) -> Option<Self> {
        match NonZeroU64::new(raw) {
            Some(raw) => Some(Self(raw)),
            None => None,
        }
    }

    /// Opaque numeric identity for this mount, including its generation.
    #[inline]
    pub const fn raw(self) -> u64 {
        self.0.get()
    }
}

/// Child matching key within a parent container.
///
/// Uses bit 0 to separate positional keys (0) from generated and business keys (1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(pub(crate) u64);

impl Key {
    /// Positional fallback key for unkeyed children.
    #[inline]
    pub const fn pos(index: usize) -> Self {
        Self((index as u64) << 1)
    }

    #[inline]
    pub(crate) const fn generated(site: u64) -> Self {
        Self((site << 1) | 1)
    }

    /// Explicit business key for dynamic lists.
    #[inline]
    pub fn of<T: Hash>(value: T) -> Self {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        value.hash(&mut h);
        Self((h.finish() << 1) | 1)
    }
}

/// Identity within a parent. A zero scope denotes an ordinary declaration.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ChildIdentity {
    pub(crate) key: Key,
    pub(crate) scope: u64,
}

impl ChildIdentity {
    #[inline]
    pub(crate) fn new(key: Key, scope: Option<Key>) -> Self {
        Self {
            key,
            scope: scope.map_or(0, |scope| scope.0),
        }
    }

    /// Preserve the existing checkpoint path and diagnostic key encoding.
    pub(crate) fn encoded_key(self) -> Key {
        if self.scope == 0 {
            self.key
        } else {
            Key::of((Key(self.scope), self.key))
        }
    }
}
