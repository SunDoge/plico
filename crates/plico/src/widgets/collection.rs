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
    /// Extract one typeahead character. Spaces are allowed inside the query.
    pub fn character(typed: &str) -> Option<char> {
        typed.parse::<char>().ok().filter(|&ch| Self::accepts(ch))
    }

    fn accepts(ch: char) -> bool {
        !ch.is_control() && (!ch.is_whitespace() || ch == ' ')
    }

    /// A space continues the current query only before its typing timeout.
    pub fn in_progress(&self, now: Duration) -> bool {
        !self.typed.is_empty() && now.saturating_sub(self.last) < Duration::from_secs(1)
    }

    /// Search from the current row, wrapping once. Return no label for rows
    /// that should be skipped. A repeated letter cycles through matching rows.
    pub fn find<L: AsRef<str>>(
        &mut self,
        ch: char,
        now: Duration,
        at: Option<usize>,
        count: usize,
        label: impl Fn(usize) -> Option<L>,
    ) -> Option<usize> {
        if count == 0 {
            return None;
        }
        let (prefix, cycle) = self.extend(ch, now)?;
        let start = at
            .filter(|&index| index < count)
            .map_or(0, |index| (index + usize::from(cycle)) % count);
        (start..count)
            .chain(0..start)
            .find(|&index| label(index).is_some_and(|s| matches_prefix(s.as_ref(), prefix)))
    }

    fn extend(&mut self, ch: char, now: Duration) -> Option<(&str, bool)> {
        if !Self::accepts(ch) {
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
        Some((prefix, cycle))
    }
}

// Most labels only need a comparison of the leading bytes. Fall back to
// Unicode lowercasing when a non-ASCII prefix may change length or context.
fn matches_prefix(label: &str, prefix: &str) -> bool {
    if let Some(head) = label.as_bytes().get(..prefix.len())
        && head.is_ascii()
    {
        return head.eq_ignore_ascii_case(prefix.as_bytes());
    }
    label.starts_with(prefix) || (!label.is_ascii() && label.to_lowercase().starts_with(prefix))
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
