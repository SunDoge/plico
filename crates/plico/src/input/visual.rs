//! Visual selections in bidi text can cover discontiguous logical ranges.
use super::{State, TextBuffer, next_revision};
use std::ops::Range;

#[derive(Clone, Default)]
pub(super) struct VisualSelection {
    pub(super) ranges: Vec<Range<usize>>,
    pub(super) affinity: [bool; 2],
}

impl TextBuffer {
    /// Logical pieces and head/anchor upstream affinities for a host-shaped selection.
    #[doc(hidden)]
    pub fn visual_selection(&self) -> Option<(Vec<Range<usize>>, [bool; 2])> {
        let state = self.0.lock().unwrap();
        state
            .visual
            .as_ref()
            .map(|v| (v.ranges.clone(), v.affinity))
    }

    /// True when the active visual or logical selection covers any text.
    pub fn has_selection(&self) -> bool {
        !self.0.lock().unwrap().range().is_empty()
    }

    /// Install ordered, disjoint grapheme ranges computed by the shaping backend.
    #[doc(hidden)]
    pub fn select_visual(
        &self,
        head: usize,
        anchor: usize,
        affinity: [bool; 2],
        ranges: Vec<Range<usize>>,
    ) {
        let mut state = self.0.lock().unwrap();
        if state.secret || !state.preedit.is_empty() {
            return;
        }
        let mut end = 0;
        if !state.value.is_char_boundary(head)
            || !state.value.is_char_boundary(anchor)
            || !ranges.iter().all(|range| {
                let valid = range.start >= end
                    && range.start < range.end
                    && state.value.is_char_boundary(range.start)
                    && state.value.is_char_boundary(range.end);
                end = range.end;
                valid
            })
        {
            return;
        }
        state.head = head;
        state.anchor = anchor;
        state.visual = Some(VisualSelection { ranges, affinity });
        state.history.end_typing();
        state.revision = next_revision();
    }
}

impl State {
    // A native text client accepts one contiguous selection. MyGO reports the
    // logical piece containing the active caret when the visual span has gaps.
    pub(super) fn native_range(&self) -> Range<usize> {
        if let Some(v) = self.visual.as_ref().filter(|v| v.ranges.len() > 1) {
            return v
                .ranges
                .iter()
                .find(|r| r.start <= self.head && self.head <= r.end)
                .cloned()
                .unwrap_or(self.head..self.head);
        }
        self.range()
    }

    pub(super) fn composition_suffix(&self, range: &Range<usize>) -> std::borrow::Cow<'_, str> {
        let suffix = &self.value[range.end..];
        let Some(v) = self.visual.as_ref().filter(|v| v.ranges.len() > 1) else {
            return suffix.into();
        };
        let mut kept = String::new();
        for pair in v.ranges.windows(2) {
            kept.push_str(&self.value[pair[0].end..pair[1].start]);
        }
        kept.push_str(suffix);
        kept.into()
    }

    pub(super) fn has_visual_range(&self) -> bool {
        self.visual.as_ref().is_some_and(|v| !v.ranges.is_empty())
    }
}
