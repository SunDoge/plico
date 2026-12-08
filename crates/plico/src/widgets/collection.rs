mod row_selection;
pub use row_selection::RowSpan;
use std::{collections::HashSet, hash::Hash, time::Duration};

/// Type-to-select for collections, following MyGO ui/input.go and ui/list.go.
/// The owner supplies the active row, its accessible labels and a logical clock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrefixSearch {
    typed: String,
    last: Duration,
}

impl PrefixSearch {
    /// A space continues the current query only before its typing timeout.
    pub fn in_progress(&self, now: Duration) -> bool {
        !self.typed.is_empty() && now.saturating_sub(self.last) < Duration::from_secs(1)
    }

    /// Extend a prefix within one second. Repeating a letter cycles matching rows,
    /// while a longer prefix first tries the current row.
    pub fn find(
        &mut self,
        typed: &str,
        now: Duration,
        at: Option<usize>,
        count: usize,
        matches: impl Fn(usize, &str) -> bool,
    ) -> Option<usize> {
        if count == 0 {
            return None;
        }
        let mut chars = typed.chars();
        let ch = chars.next()?;
        if chars.next().is_some() || ch.is_control() || (ch.is_whitespace() && ch != ' ') {
            return None;
        }
        if !self.in_progress(now) {
            self.typed.clear();
        }
        if ch == ' ' && self.typed.is_empty() {
            return None;
        }
        self.last = now;
        self.typed.extend(ch.to_lowercase());
        let first = self.typed.chars().next()?;
        let cycle = self.typed.chars().all(|ch| ch == first);
        let prefix = if cycle {
            &self.typed[..first.len_utf8()]
        } else {
            &self.typed
        };
        let start = at
            .filter(|&index| index < count)
            .map_or(0, |index| (index + usize::from(cycle)) % count);
        (start..count)
            .chain(0..start)
            .find(|&index| matches(index, prefix))
    }
}

/// Apply a non-range selection while keeping the no-change path allocation free.
pub fn choose_key<K: Eq + Hash + Clone>(chosen: &mut HashSet<K>, key: &K, toggle: bool) -> bool {
    if toggle {
        if !chosen.remove(key) {
            chosen.insert(key.clone());
        }
    } else if chosen.len() != 1 || !chosen.contains(key) {
        chosen.clear();
        chosen.insert(key.clone());
    } else {
        return false;
    }
    true
}
