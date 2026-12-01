//! MyGO ui/list.go, extendBy and lead at 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc.
//! See licenses/MyGo-MIT.txt.
use std::{collections::HashSet, hash::Hash};

/// The last range extended from the pivot. Independent Cmd-click selections
/// survive extending or retracting this span in the macOS selection model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowSpan(isize);

impl RowSpan {
    pub fn between(pivot: usize, to: usize) -> Self {
        Self((to as isize).saturating_sub(pivot as isize))
    }

    pub fn extend<K: Eq + Hash>(
        &mut self,
        chosen: &mut HashSet<K>,
        pivot: usize,
        to: usize,
        key: impl Fn(usize) -> Option<K>,
        additive: bool,
        mac: bool,
    ) -> bool {
        let range = pivot.min(to)..=pivot.max(to);
        let changed = if mac || additive {
            let mut changed = false;
            if mac {
                let previous = pivot.saturating_add_signed(self.0);
                for i in pivot.min(previous)..=pivot.max(previous) {
                    if !range.contains(&i)
                        && let Some(id) = key(i)
                    {
                        changed |= chosen.remove(&id);
                    }
                }
            }
            for id in range.filter_map(key) {
                changed |= chosen.insert(id);
            }
            changed
        } else {
            let replacement = range.filter_map(key).collect();
            if *chosen == replacement {
                false
            } else {
                *chosen = replacement;
                true
            }
        };
        *self = Self::between(pivot, to);
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_range_policy_skips_headers_and_keeps_separate_rows_on_mac() {
        for mac in [false, true] {
            let mut span = RowSpan::default();
            let mut keys = HashSet::from([0, 4]);
            let item = |i: usize| (i != 3).then_some(i);
            span.extend(&mut keys, 4, 2, item, true, mac);
            assert_eq!(keys, HashSet::from([0, 2, 4]));
            span.extend(&mut keys, 4, 4, item, false, mac);
            assert_eq!(
                keys,
                if mac {
                    HashSet::from([0, 4])
                } else {
                    HashSet::from([4])
                }
            );
        }
    }
}
