//! Count- and byte-limited caches for derived renderer resources.
use lru::LruCache;
use std::{hash::Hash, num::NonZeroUsize};

pub struct ByteLru<K, V> {
    entries: LruCache<K, (V, usize)>,
    bytes: usize,
}

impl<K: Hash + Eq, V> ByteLru<K, V> {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: LruCache::new(NonZeroUsize::new(capacity).unwrap()),
            bytes: 0,
        }
    }

    pub fn sparse(capacity: usize) -> Self {
        Self {
            entries: LruCache::sparse(NonZeroUsize::new(capacity).unwrap()),
            bytes: 0,
        }
    }

    #[inline]
    pub fn get(&mut self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|(value, _)| value)
    }

    pub fn stats(&self) -> (usize, usize) {
        (self.entries.len(), self.bytes)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }

    /// Admit only entries that fit. Count replacements and evictions, preserving
    /// unrelated hot entries when a single oversized result bypasses storage.
    #[inline]
    pub fn put(&mut self, key: K, value: V, bytes: usize, limit: usize) -> u64 {
        let before = self.entries.len();
        if bytes > limit {
            self.trim_to_bytes(limit);
            return (before - self.entries.len()) as u64;
        }
        if let Some((_, (_, old_bytes))) = self.entries.push(key, (value, bytes)) {
            self.bytes -= old_bytes;
        }
        // The new MRU entry fits on its own. Trim the older payload first
        // so even near usize::MAX the sum never overflows.
        self.trim_to_bytes(limit - bytes);
        self.bytes += bytes;
        (before + 1 - self.entries.len()) as u64
    }

    /// Evict least recently used entries without changing the insertion budget.
    pub fn trim_to_bytes(&mut self, limit: usize) {
        while self.bytes > limit {
            let Some((_, (_, old_bytes))) = self.entries.pop_lru() else {
                break;
            };
            self.bytes -= old_bytes;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ByteLru;

    #[test]
    fn trim_retains_recent_entries_within_budget() {
        let mut cache = ByteLru::new(4);
        cache.put(1, 'a', 3, 10);
        cache.put(2, 'b', 4, 10);
        assert_eq!(cache.get(&1), Some(&'a'));
        cache.trim_to_bytes(3);
        assert_eq!(cache.stats(), (1, 3));
        assert_eq!(cache.get(&2), None);
        assert_eq!(cache.get(&1), Some(&'a'));
        cache.trim_to_bytes(0);
        assert_eq!(cache.stats(), (0, 0));
    }

    #[test]
    fn replacement_at_capacity_and_oversized_bypass_preserve_hot_entries() {
        let mut cache = ByteLru::new(2);
        cache.put(1, 'a', 2, 4);
        cache.put(2, 'b', 2, 4);
        assert_eq!(cache.get(&1), Some(&'a'));
        assert_eq!(cache.put(1, 'c', 2, 4), 1);
        assert_eq!(cache.put(3, 'z', 5, 4), 0);
        assert_eq!(cache.stats(), (2, 4));
        assert_eq!(cache.get(&3), None);
        assert_eq!(cache.get(&2), Some(&'b'));
        assert_eq!(cache.get(&1), Some(&'c'));
        assert_eq!(cache.put(3, 'z', 5, 2), 1);
        assert_eq!(cache.stats(), (1, 2));
        assert_eq!(cache.get(&1), Some(&'c'));
        cache.clear();
        assert_eq!(cache.stats(), (0, 0));
    }

    #[test]
    fn byte_and_count_pressure_are_accounted_together_without_overflow() {
        let mut cache = ByteLru::sparse(2);
        cache.put(1, (), 1, usize::MAX);
        cache.put(2, (), 1, usize::MAX);
        assert_eq!(cache.put(3, (), usize::MAX, usize::MAX), 2);
        assert_eq!(cache.stats(), (1, usize::MAX));
        assert_eq!(cache.put(3, (), 0, 0), 1);
        assert_eq!(cache.stats(), (1, 0));
        assert!(cache.get(&3).is_some());
    }
}
