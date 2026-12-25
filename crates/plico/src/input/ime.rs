use super::{State, TextBuffer, filter_input, next_revision};
use crate::TextInputSnapshot;
use std::{ops::Range, time::Duration};
use unicode_segmentation::UnicodeSegmentation;
use zeroize::{Zeroize, Zeroizing};

// Winit's ImeSurroundingText accepts fewer than 4000 UTF-8 bytes.
const SURROUNDING_BYTES: usize = 3999;

pub(super) struct PointerCommit {
    range: Range<usize>,
    revision: u64,
    undoable: bool,
    received_end: bool,
    confirmed_at: Duration,
}

impl State {
    pub(super) fn update_preedit(
        &mut self,
        text: Zeroizing<String>,
        selection: Option<(usize, usize)>,
    ) {
        if text.is_empty() {
            if let Some(pending) = &mut self.pointer_commit {
                pending.received_end = true;
            }
        } else {
            self.pointer_commit = None;
        }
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

    /// Confirm marked text at its original selection and map a hit from the displayed
    /// line into the committed line. A length limit can shorten the marked span.
    #[doc(hidden)]
    pub fn confirm_pointer_preedit(
        &self,
        hit: usize,
        revealed: bool,
        max_length: usize,
        now: Duration,
    ) -> usize {
        let mut s = self.0.lock().unwrap();
        if s.preedit.is_empty() {
            s.pointer_commit = None;
            return hit;
        }
        let preedit = std::mem::take(&mut s.preedit);
        let masked = s.secret && !revealed;
        let display_len = |text: &str| {
            if masked {
                text.graphemes(true).count() * '•'.len_utf8()
            } else {
                text.len()
            }
        };
        let selected = s.range();
        let start = display_len(&s.value[..selected.start]);
        let old_end = start + display_len(&preedit);
        s.history.end_typing();
        s.insert(&preedit, None, max_length);
        let inserted = selected.start..s.head;
        let new_end = start + display_len(&s.value[inserted.clone()]);
        let mapped = if hit <= start {
            hit
        } else if hit >= old_end {
            new_end + (hit - old_end)
        } else {
            let offset = hit - start;
            let byte = if masked {
                preedit
                    .grapheme_indices(true)
                    .nth(offset / '•'.len_utf8())
                    .map_or(preedit.len(), |(i, _)| i)
            } else {
                preedit.floor_char_boundary(offset)
            };
            (start + display_len(&filter_input(&preedit[..byte], s.multiline))).min(new_end)
        };
        s.pointer_commit = Some(PointerCommit {
            confirmed_at: now,
            received_end: false,
            undoable: !s.secret && (!selected.is_empty() || !inserted.is_empty()),
            range: inserted,
            revision: s.value_revision,
        });
        s.revision = next_revision();
        s.layout_revision = s.revision;
        mapped
    }

    /// End the host's opportunity to deliver the result of a pointer-confirmed composition.
    #[doc(hidden)]
    pub fn end_pointer_composition(&self) {
        self.0.lock().unwrap().pointer_commit = None;
    }

    /// Deliver a native IME result. Some hosts send an empty preedit followed by the
    /// definitive candidate after a pointer press has already accepted the marked span.
    #[doc(hidden)]
    pub fn commit_ime_text(&self, text: Zeroizing<String>, max_length: usize, now: Duration) {
        let mut s = self.0.lock().unwrap();
        // The host supplies no composition ID. Only reconcile an end/result
        // pair arriving during pointer handling or its immediate native callbacks.
        // Standalone commits (e.g. an input method's symbol palette) are insertions.
        const MAX_END_LATENCY: Duration = Duration::from_millis(250);
        let prior = s.pointer_commit.take().filter(|p| {
            p.received_end
                && p.revision == s.value_revision
                && now
                    .checked_sub(p.confirmed_at)
                    .is_some_and(|age| age <= MAX_END_LATENCY)
        });
        if let Some(prior) = prior {
            if text.is_empty() || s.value[prior.range.clone()] == *text {
                return;
            }
            let selection = [s.head, s.anchor];
            if prior.undoable {
                // Replace the provisional history step so a single undo restores the original selection.
                s.take_back(false);
            } else {
                s.anchor = prior.range.start;
                s.head = prior.range.end;
            }
            s.insert(&text, None, max_length);
            let end = s.head;
            [s.head, s.anchor] = selection.map(|offset| {
                let byte = if offset >= prior.range.end {
                    end + (offset - prior.range.end)
                } else if offset <= prior.range.start {
                    offset
                } else {
                    offset.min(end)
                };
                s.value_position(byte)
            });
        } else {
            s.history.end_typing();
            s.insert(&text, None, max_length);
        }
        s.revision = next_revision();
        s.layout_revision = s.revision;
    }

    /// Commit a native result with explicit UTF-8 selection offsets.
    pub fn commit_ime_text_with_selection(
        &self,
        text: &str,
        selection: ImeCommitSelection,
        max_length: usize,
    ) {
        let mut state = self.0.lock().unwrap();
        state.pointer_commit = None;
        state.history.end_typing();
        let revision = state.value_revision;
        let start = if text.is_empty() {
            state.preedit.zeroize();
            state.head
        } else {
            let start = state
                .visual
                .as_ref()
                .and_then(|visual| visual.ranges.first())
                .map_or_else(|| state.range().start, |range| range.start);
            state.insert(text, None, max_length);
            start
        };
        if !state.secret
            && let Some([anchor, head]) = selection.resolve(start..state.head)
            && state.value.is_char_boundary(anchor)
            && state.value.is_char_boundary(head)
        {
            state.visual = None;
            state.anchor = anchor;
            state.head = head;
            if revision != state.value_revision {
                state.history.update_selection_after([head, anchor]);
            }
        }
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
        let composing = !s.preedit.is_empty();
        let range = if composing {
            s.range()
        } else {
            s.native_range()
        };
        let start = s.value[..range.start].encode_utf16().count();
        let suffix;
        let (left, right, anchor, selection, reversed, marked) = if composing {
            suffix = s.composition_suffix(&range);
            let (a, h) = s.preedit_selection;
            let selected = start + s.preedit[..a.min(h)].encode_utf16().count()
                ..start + s.preedit[..a.max(h)].encode_utf16().count();
            (
                &s.value[..range.start],
                &*suffix,
                range.start,
                selected,
                h < a,
                Some(start..start + s.preedit.encode_utf16().count()),
            )
        } else {
            let end = start + s.value[range.clone()].encode_utf16().count();
            let reversed = s.head == range.start && !range.is_empty();
            let anchor = if reversed { range.end } else { range.start };
            (
                &s.value[..s.head],
                &s.value[s.head..],
                anchor,
                start..end,
                reversed,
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
        let suffix;
        let parts: [&str; 3] = if state.preedit.is_empty() {
            [&state.value, "", ""]
        } else {
            suffix = state.composition_suffix(&selection);
            [&state.value[..selection.start], &state.preedit, &suffix]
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

/// UTF-8 selection offsets supplied with a committed input-method update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImeCommitSelection {
    /// Signed UTF-8 byte offset for the fixed end of the selection.
    pub anchor: i32,
    /// Signed UTF-8 byte offset for the moving end of the selection.
    pub caret: i32,
}

impl ImeCommitSelection {
    /// Negative offsets start at the beginning of the insertion. Other offsets
    /// start at its end. The caller verifies character boundaries in its text.
    pub fn resolve(self, inserted: Range<usize>) -> Option<[usize; 2]> {
        let endpoint = |offset: i32| {
            if offset < 0 {
                inserted.start.checked_sub(offset.unsigned_abs() as usize)
            } else {
                inserted.end.checked_add(offset as usize)
            }
        };
        Some([endpoint(self.anchor)?, endpoint(self.caret)?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::InputEdit;

    #[test]
    fn committed_selection_tracks_utf8_and_survives_redo() {
        let buffer = TextBuffer::new();
        buffer.set("a😀bc".to_owned().into());
        buffer.edit(InputEdit::SelectRange(1, 5));
        buffer.commit_ime_text_with_selection(
            "漢",
            ImeCommitSelection {
                anchor: 1,
                caret: -1,
            },
            0,
        );
        assert_eq!(buffer.text().as_deref(), Some("a漢bc"));
        assert_eq!(buffer.selection_bytes(), (0, 5));
        buffer.edit(InputEdit::Undo);
        assert_eq!(buffer.selection_bytes(), (5, 1));
        buffer.edit(InputEdit::Redo);
        assert_eq!(buffer.selection_bytes(), (0, 5));
        // Byte 2 lies inside 漢, so the update leaves both endpoints alone.
        buffer.commit_ime_text_with_selection(
            "",
            ImeCommitSelection {
                anchor: 2,
                caret: 1,
            },
            0,
        );
        assert_eq!(buffer.selection_bytes(), (0, 5));
    }

    #[test]
    fn clipped_pointer_commit_maps_suffix_and_limits_the_late_candidate() {
        let buffer = TextBuffer::new();
        buffer.set("abcd".to_owned().into());
        buffer.edit(InputEdit::SelectRange(1, 3));
        buffer.set_preedit("😀😀".to_owned().into(), None);
        let hit = buffer.confirm_pointer_preedit("a😀😀d".len(), false, 5, Duration::ZERO);
        assert_eq!(hit, "a😀d".len());
        buffer.edit(InputEdit::Select(hit, false));
        buffer.set_preedit(Default::default(), None);
        buffer.commit_ime_text("😀😀".to_owned().into(), 5, Duration::ZERO);
        assert_eq!(buffer.text().as_deref(), Some("a😀d"));
        assert_eq!(buffer.selection_bytes(), (hit, hit));
        buffer.edit(InputEdit::Undo);
        assert_eq!(buffer.text().as_deref(), Some("abcd"));
    }

    #[test]
    fn late_commit_preserves_unselected_pieces_of_a_visual_selection() {
        let buffer = TextBuffer::new();
        buffer.set("abcdef".to_owned().into());
        buffer.select_visual(5, 1, [false, false], vec![1..2, 4..5]);
        buffer.set_preedit("仮".to_owned().into(), None);
        let shown = "a仮cdf";
        assert_eq!(buffer.presentation().text, shown);
        let hit = buffer.confirm_pointer_preedit(shown.len(), false, 0, Duration::ZERO);
        buffer.edit(InputEdit::Select(hit, false));
        buffer.set_preedit(Default::default(), None);
        buffer.commit_ime_text("決定".to_owned().into(), 0, Duration::ZERO);
        assert_eq!(buffer.text().as_deref(), Some("a決定cdf"));
        buffer.edit(InputEdit::Undo);
        assert_eq!(buffer.text().as_deref(), Some("abcdef"));
    }

    #[test]
    fn masked_pointer_commit_uses_bullet_offsets_and_keeps_secret_undo_disabled() {
        let buffer = TextBuffer::new();
        buffer.set_secret(true);
        buffer.set("abcd".to_owned().into());
        buffer.edit(InputEdit::SelectRange(3, 9));
        buffer.set_preedit("あ😀".to_owned().into(), None);
        let hit = buffer.confirm_pointer_preedit(6, false, 0, Duration::ZERO);
        buffer.edit(InputEdit::Select(hit, false));
        assert_eq!(buffer.selection_display_bytes(), (6, 6));
        buffer.set_preedit(Default::default(), None);
        buffer.commit_ime_text("漢".to_owned().into(), 0, Duration::ZERO);
        assert!(buffer.with_value(|s| s == "a漢d"));
        assert_eq!(buffer.selection_display_bytes(), (6, 6));
        assert!(buffer.ime_snapshot().is_none());
        assert!(!buffer.can_undo());
    }
}
