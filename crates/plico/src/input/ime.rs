use super::{State, TextBuffer, next_revision};
use crate::TextInputSnapshot;
use std::ops::Range;
use zeroize::Zeroizing;

// Winit's ImeSurroundingText accepts fewer than 4000 UTF-8 bytes.
const SURROUNDING_BYTES: usize = 3999;

impl State {
    pub(super) fn update_preedit(
        &mut self,
        text: Zeroizing<String>,
        selection: Option<(usize, usize)>,
    ) {
        self.preedit_selection = selection
            .filter(|&(a, h)| text.is_char_boundary(a) && text.is_char_boundary(h))
            .unwrap_or((text.len(), text.len()));
        self.preedit = text;
    }
}

impl TextBuffer {
    /// Update native composition and its selection in preedit UTF-8 byte offsets.
    pub fn set_preedit(&self, text: Zeroizing<String>, selection: Option<(usize, usize)>) {
        let mut state = self.0.lock().unwrap();
        state.history.end_typing();
        state.update_preedit(text, selection);
        state.revision = next_revision();
        state.layout_revision = state.revision;
    }

    /// Bounded native surrounding text and absolute UTF-16 document ranges.
    /// Secret buffers decline even when the field reveals its painted value.
    pub fn ime_snapshot(&self) -> Option<TextInputSnapshot> {
        let s = self.0.lock().unwrap();
        if s.secret {
            return None;
        }
        let range = s.range();
        let start = s.value[..range.start].encode_utf16().count();
        let composing = !s.preedit.is_empty();
        let (left, right, anchor, selection, reversed, marked) = if composing {
            let (a, h) = s.preedit_selection;
            let selected = start + s.preedit[..a.min(h)].encode_utf16().count()
                ..start + s.preedit[..a.max(h)].encode_utf16().count();
            (
                &s.value[..range.start],
                &s.value[range.end..],
                range.start,
                selected,
                h < a,
                Some(start..start + s.preedit.encode_utf16().count()),
            )
        } else {
            let end = start + s.value[range].encode_utf16().count();
            (
                &s.value[..s.head],
                &s.value[s.head..],
                s.anchor,
                start..end,
                s.head < s.anchor,
                None,
            )
        };
        let before = left
            .len()
            .min((SURROUNDING_BYTES / 2).max(SURROUNDING_BYTES.saturating_sub(right.len())));
        let from = left.ceil_char_boundary(left.len() - before);
        let cursor = left.len() - from;
        let after = right.floor_char_boundary((SURROUNDING_BYTES - cursor).min(right.len()));
        let mut surrounding = String::with_capacity(cursor + after);
        surrounding.push_str(&left[from..]);
        surrounding.push_str(&right[..after]);
        Some(TextInputSnapshot {
            marked_range: marked,
            selection,
            selection_reversed: reversed,
            surrounding_anchor: anchor.saturating_sub(from).min(surrounding.len()),
            surrounding_cursor: cursor,
            surrounding,
            multiline: s.multiline,
            caret: None,
        })
    }
    /// Query the displayed document (including preedit) in UTF-16 units.
    /// Endpoints inside a surrogate pair round down. Secret buffers decline.
    pub fn ime_query_text(&self, range: Range<usize>) -> Option<crate::ImeRangeResult<String>> {
        let state = self.0.lock().unwrap();
        if state.secret {
            return None;
        }
        let selection = state.range();
        let parts: [&str; 3] = if state.preedit.is_empty() {
            [&state.value, "", ""]
        } else {
            [
                &state.value[..selection.start],
                &state.preedit,
                &state.value[selection.end..],
            ]
        };
        let start = range.start.min(range.end);
        let end = range.start.max(range.end);
        let mut actual_start = 0;
        let mut offset = 0;
        let mut value = String::new();
        for ch in parts.into_iter().flat_map(str::chars) {
            let next = offset + ch.len_utf16();
            if next > end {
                break;
            }
            if next <= start {
                actual_start = next;
            } else {
                value.push(ch);
            }
            offset = next;
        }
        Some(crate::ImeRangeResult {
            value,
            actual_range: Some(actual_start..offset),
        })
    }
}
