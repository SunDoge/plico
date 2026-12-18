//! Native editor storage. Deliberately neither Debug nor Serialize.
mod history;
mod ime;
mod visual;
mod word;
use history::History;
pub use ime::ImeCommitSelection;
#[cfg(not(target_has_atomic = "64"))]
use portable_atomic::AtomicU64;
#[cfg(target_has_atomic = "64")]
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::{
    collections::VecDeque,
    ops::Range,
    sync::{Arc, Mutex},
    time::Duration,
};
use unicode_segmentation::UnicodeSegmentation;
pub use word::visual_word_boundary;
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone)]
pub struct TextBuffer(Arc<Mutex<State>>);
struct State {
    value: Zeroizing<String>,
    preedit: Zeroizing<String>,
    preedit_selection: (usize, usize),
    pointer_commit: Option<ime::PointerCommit>,
    secret: bool,
    multiline: bool,
    head: usize,
    anchor: usize,
    revision: u64,
    value_revision: u64,
    layout_revision: u64,
    caret_box: Option<(u64, [f32; 4])>,
    submitted: u64,
    navigation: VecDeque<InputNavigation>,
    history: History,
    visual: Option<visual::VisualSelection>,
}
/// Navigation emitted by an opt-in search/command input, without moving editor focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputNavigation {
    Previous,
    Next,
    PageUp,
    PageDown,
    Cancel,
    EmptyBackspace,
}
/// Text insertion owns and zeroizes its temporary value.
pub enum InputEdit {
    Navigate(InputNavigation),
    Insert(Zeroizing<String>),
    /// Replace the full committed value as one undoable edit.
    ReplaceAll(Zeroizing<String>),
    /// Committed keyboard text. Adjacent single-character edits may coalesce.
    Type(Zeroizing<String>),
    Undo,
    Redo,
    Preedit(Zeroizing<String>),
    ClearPreedit,
    Backspace,
    Delete,
    /// Move to the adjacent word in the visual arrow direction.
    MoveWord {
        right: bool,
        extend: bool,
    },
    /// Remove the selection or the adjacent word in logical text order.
    DeleteWord {
        forward: bool,
    },
    Left(bool),
    Right(bool),
    Home(bool),
    End(bool),
    SelectAll,
    Select(usize, bool),
    /// Select a committed value byte position rather than a masked display
    /// position. Hosts use this when a secret is explicitly revealed and its
    /// painted layout therefore uses the real UTF-8 coordinates.
    SelectValue(usize, bool),
    /// Select display-coordinate anchor/head positions, snapping to graphemes.
    SelectRange(usize, usize),
    /// Select a Unicode word, optionally extending an initial display range.
    SelectWord {
        at: usize,
        extend_from: Option<(usize, usize)>,
    },
    /// Select the logical paragraph, including its terminating hard separator.
    SelectParagraph {
        at: usize,
        extend_from: Option<(usize, usize)>,
    },
    DeleteSurrounding(usize, usize),
    Submit,
}
/// Safe to shape/paint: password buffers expose bullets only.
pub struct InputPresentation {
    pub text: String,
    pub head: usize,
    pub anchor: usize,
    pub composing: bool,
    #[doc(hidden)]
    pub layout_revision: u64,
}
fn next_revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Default for TextBuffer {
    fn default() -> Self {
        Self::new()
    }
}
impl TextBuffer {
    pub fn new() -> Self {
        Self::create(false, false)
    }
    pub fn secret() -> Self {
        Self::create(true, false)
    }
    /// Plain-text editor storage that preserves line breaks and wraps in the host.
    /// Secret buffers remain single-line.
    pub fn multiline() -> Self {
        Self::create(false, true)
    }
    pub fn is_multiline(&self) -> bool {
        self.0.lock().unwrap().multiline
    }
    fn create(secret: bool, multiline: bool) -> Self {
        Self(Arc::new(Mutex::new(State {
            value: Zeroizing::new(String::new()),
            preedit: Zeroizing::new(String::new()),
            preedit_selection: (0, 0),
            pointer_commit: None,
            secret,
            multiline,
            head: 0,
            anchor: 0,
            revision: next_revision(),
            value_revision: 0,
            layout_revision: next_revision(),
            caret_box: None,
            submitted: 0,
            navigation: VecDeque::new(),
            history: History::default(),
            visual: None,
        })))
    }
    #[doc(hidden)]
    pub fn same_storage(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn is_composing(&self) -> bool {
        !self.0.lock().unwrap().preedit.is_empty()
    }
    #[doc(hidden)]
    pub fn selection_contains(&self, offset: usize, revealed: bool) -> bool {
        let state = self.0.lock().unwrap();
        let position = if revealed {
            state.value_position(offset)
        } else {
            state.display_position(offset)
        };
        if let Some(v) = &state.visual {
            return v.ranges.iter().any(|r| r.contains(&position));
        }
        let range = state.range();
        !range.is_empty() && position >= range.start && position <= range.end
    }
    pub fn selection_bytes(&self) -> (usize, usize) {
        let s = self.0.lock().unwrap();
        if s.secret { (0, 0) } else { (s.head, s.anchor) }
    }

    /// Latest focused caret box, relative to the editor's content box.
    /// Available for non-secret buffers after the host has laid out the current revision.
    pub fn caret_box(&self) -> Option<[f32; 4]> {
        let state = self.0.lock().unwrap();
        state
            .caret_box
            .filter(|(revision, _)| !state.secret && *revision == state.revision)
            .map(|(_, rect)| rect)
    }

    #[doc(hidden)]
    pub fn set_host_caret_box(&self, revision: u64, rect: Option<[f32; 4]>) {
        let mut state = self.0.lock().unwrap();
        if !state.secret && revision == state.revision {
            state.caret_box = rect.map(|rect| (revision, rect));
        }
    }
    /// Committed selection in display UTF-8 bytes. Secret buffers expose only
    /// bullet offsets, never underlying secret byte positions or content.
    pub fn selection_display_bytes(&self) -> (usize, usize) {
        let s = self.0.lock().unwrap();
        if s.secret {
            (
                s.value[..s.head].graphemes(true).count() * 3,
                s.value[..s.anchor].graphemes(true).count() * 3,
            )
        } else {
            (s.head, s.anchor)
        }
    }
    pub fn is_secret(&self) -> bool {
        self.0.lock().unwrap().secret
    }
    /// Show or hide the secret without losing content or caret state.
    /// Revealing keeps the buffer's secret protections for IME and clipboard
    /// away from the editor; only the painted presentation changes. Bumps
    /// the revision so dependent layouts repaint.
    pub fn set_secret(&self, secret: bool) {
        let mut state = self.0.lock().unwrap();
        if state.secret == secret {
            return;
        }
        state.visual = None;
        state.pointer_commit = None;
        state.secret = secret;
        state.history = History::default();
        state.revision = next_revision();
        state.layout_revision = state.revision;
    }
    pub fn is_empty(&self) -> bool {
        self.0.lock().unwrap().value.is_empty()
    }
    pub fn revision(&self) -> u64 {
        self.0.lock().unwrap().revision
    }
    /// Submit counter; transports use it to detect Enter across images.
    pub fn submitted_count(&self) -> u64 {
        self.0.lock().unwrap().submitted
    }
    /// Committed content revision, excluding caret and preedit presentation changes.
    pub fn value_revision(&self) -> u64 {
        self.0.lock().unwrap().value_revision
    }

    /// The committed public value, layout revision and scalar anchor/head.
    #[doc(hidden)]
    pub fn accessible_text_snapshot(&self) -> Option<(String, u64, [usize; 2])> {
        let state = self.0.lock().unwrap();
        (!state.secret).then(|| {
            let selection =
                [state.anchor, state.head].map(|byte| state.value[..byte].chars().count());
            (state.value.to_string(), state.layout_revision, selection)
        })
    }

    /// Set a selection reported against a committed, non-secret text snapshot.
    #[doc(hidden)]
    pub fn select_accessible(&self, revision: u64, selection: [usize; 2]) -> bool {
        let mut state = self.0.lock().unwrap();
        if state.secret || state.layout_revision != revision {
            return false;
        }
        let byte_at = |offset| {
            state
                .value
                .char_indices()
                .nth(offset)
                .map_or(state.value.len(), |(byte, _)| byte)
        };
        let [anchor, head] = selection.map(|offset| state.value_position(byte_at(offset)));
        state.history.end_typing();
        state.visual = None;
        state.anchor = anchor;
        state.head = head;
        state.revision = next_revision();
        if !state.preedit.is_empty() {
            state.preedit.zeroize();
            state.layout_revision = state.revision;
        }
        true
    }

    /// Read ordinary text. Secret buffers refuse to return a plain String.
    pub fn text(&self) -> Option<String> {
        let s = self.0.lock().unwrap();
        (!s.secret).then(|| s.value.to_string())
    }
    /// Borrow the value for a native editor or transport. Never log or retain it.
    /// Unlike `text`, this explicitly grants access to secret values.
    pub fn with_value<R>(&self, f: impl FnOnce(&str) -> R) -> R {
        f(&self.0.lock().unwrap().value)
    }
    /// Move the value out, leaving an empty editor. The caller owns zeroization.
    pub fn take(&self) -> Zeroizing<String> {
        let mut s = self.0.lock().unwrap();
        let result = std::mem::take(&mut s.value);
        s.visual = None;
        s.history = History::default();
        s.pointer_commit = None;
        s.preedit.zeroize();
        s.head = 0;
        s.anchor = 0;
        s.revision = next_revision();
        s.value_revision = s.value_revision.saturating_add(1);
        s.layout_revision = s.revision;
        result
    }
    pub fn clear(&self) {
        drop(self.take());
    }
    pub fn set(&self, value: Zeroizing<String>) {
        let mut state = self.0.lock().unwrap();
        let value = filter_input(&value, state.multiline);
        state.pointer_commit = None;
        state.set_from_app(&value);
        state.preedit.zeroize();
        state.revision = next_revision();
        state.layout_revision = state.revision;
    }
    pub fn can_undo(&self) -> bool {
        self.0.lock().unwrap().history.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.0.lock().unwrap().history.can_redo()
    }
    pub fn selected_text(&self) -> Option<String> {
        let s = self.0.lock().unwrap();
        (!s.secret).then(|| match &s.visual {
            Some(visual) => visual.ranges.iter().map(|r| &s.value[r.clone()]).collect(),
            None => s.value[s.range()].to_owned(),
        })
    }
    pub fn selection_utf16(&self) -> Range<usize> {
        let s = self.0.lock().unwrap();
        if s.secret {
            return 0..0;
        }
        let r = s.native_range();
        s.value[..r.start].encode_utf16().count()..s.value[..r.end].encode_utf16().count()
    }
    pub fn presentation(&self) -> InputPresentation {
        self.presentation_with(false)
    }
    /// [`Self::presentation`] with an explicit reveal: a secret buffer
    /// whose host shows it paints its real text at true byte offsets,
    /// keeping caret, selection and preedit in sync with what is shown.
    pub fn presentation_with(&self, reveal: bool) -> InputPresentation {
        let s = self.0.lock().unwrap();
        let range = s.range();
        let composing = !s.preedit.is_empty();
        if s.secret && !reveal {
            let count = s.value.graphemes(true).count();
            let start = s.value[..range.start].graphemes(true).count();
            let head = s.value[..s.head].graphemes(true).count();
            let anchor = s.value[..s.anchor].graphemes(true).count();
            let pre = s.preedit.graphemes(true).count();
            let selected = s.value[range].graphemes(true).count();
            InputPresentation {
                text: "•".repeat(if composing {
                    count - selected + pre
                } else {
                    count
                }),
                head: if composing {
                    (start + pre) * 3
                } else {
                    head * 3
                },
                anchor: if composing {
                    (start + pre) * 3
                } else {
                    anchor * 3
                },
                composing,
                layout_revision: s.layout_revision,
            }
        } else {
            let mut text = s.value.to_string();
            let (anchor, head) = if composing {
                text.truncate(range.start);
                text.push_str(&s.preedit);
                text.push_str(&s.composition_suffix(&range));
                (
                    range.start + s.preedit_selection.0,
                    range.start + s.preedit_selection.1,
                )
            } else {
                (s.anchor, s.head)
            };
            InputPresentation {
                text,
                head,
                anchor,
                composing,
                layout_revision: s.layout_revision,
            }
        }
    }
    pub fn edit(&self, edit: InputEdit) {
        self.edit_with_time(edit, None, 0);
    }

    /// Apply native input at the host clock's timestamp for typing history.
    pub fn edit_at(&self, edit: InputEdit, now: Duration) {
        self.edit_with_time(edit, Some(now), 0);
    }

    /// Delete an exact byte range supplied by the input method, preserving
    /// both ends of the selection after accounting for the removed text.
    pub fn delete_ime_range(&self, offset: isize, length: usize) {
        let mut state = self.0.lock().unwrap();
        if state.secret || length == 0 {
            return;
        }
        let Some(start) = state.head.checked_add_signed(offset) else {
            return;
        };
        let Some(end) = start.checked_add(length) else {
            return;
        };
        if state.value.get(start..end).is_none() {
            return;
        }
        state.delete_ime_range(start..end);
        state.preedit.zeroize();
        state.pointer_commit = None;
        state.revision = next_revision();
        state.layout_revision = state.revision;
    }

    /// Apply an insertion as authored by the active control. The limit is
    /// local to this edit, so other controls may share the same buffer.
    #[doc(hidden)]
    pub fn edit_user(&self, edit: InputEdit, now: Duration, max_length: usize) {
        self.edit_with_time(edit, Some(now), max_length);
    }

    fn edit_with_time(&self, edit: InputEdit, now: Option<Duration>, max_length: usize) {
        let mut s = self.0.lock().unwrap();
        let before = s.value_revision;
        let had_preedit = !s.preedit.is_empty();
        if !matches!(edit, InputEdit::Type(_) | InputEdit::Backspace) {
            s.history.end_typing();
        }
        let extend = |s: &mut State, head: usize, shift: bool| {
            s.head = head;
            if !shift {
                s.anchor = head;
            }
        };
        if !matches!(
            edit,
            InputEdit::Insert(_)
                | InputEdit::Preedit(_)
                | InputEdit::ClearPreedit
                | InputEdit::Type(_)
                | InputEdit::Backspace
                | InputEdit::Delete
                | InputEdit::DeleteWord { .. }
                | InputEdit::Undo
                | InputEdit::Redo
        ) {
            s.visual = None;
        }
        match edit {
            InputEdit::Backspace | InputEdit::Delete | InputEdit::DeleteWord { .. }
                if s.has_visual_range() =>
            {
                s.replace_visual("");
            }
            InputEdit::Navigate(action) => s.navigation.push_back(action),
            InputEdit::Preedit(value) => s.update_preedit(value, None),
            InputEdit::ClearPreedit => {
                s.pointer_commit = None;
                s.preedit.zeroize();
            }
            InputEdit::Insert(value) => s.insert(&value, None, max_length),
            InputEdit::ReplaceAll(value) => {
                s.anchor = 0;
                s.head = s.value.len();
                s.insert(&value, None, max_length);
            }
            InputEdit::Type(value) => s.insert(&value, now, max_length),
            InputEdit::Backspace => {
                let (range, typing) = if s.range().is_empty() {
                    (s.backspace_start()..s.head, now)
                } else {
                    (s.range(), None)
                };
                s.replace_recorded(range, "", typing);
            }
            InputEdit::Delete => {
                let range = if s.range().is_empty() {
                    s.head..s.next()
                } else {
                    s.range()
                };
                s.replace_recorded(range, "", None);
            }
            InputEdit::Undo | InputEdit::Redo => {
                s.preedit.zeroize();
                s.take_back(matches!(edit, InputEdit::Redo));
            }
            InputEdit::MoveWord {
                right,
                extend: shift,
            } => {
                let at = s.visual_word_edge(right);
                extend(&mut s, at, shift);
            }
            InputEdit::DeleteWord { forward } => {
                let range = if s.range().is_empty() {
                    let edge = s.word_edge(forward);
                    edge.min(s.head)..edge.max(s.head)
                } else {
                    s.range()
                };
                s.replace_recorded(range, "", None);
            }
            InputEdit::Left(shift) => {
                let at = if !shift && s.head != s.anchor {
                    s.range().start
                } else {
                    s.previous()
                };
                extend(&mut s, at, shift);
            }
            InputEdit::Right(shift) => {
                let at = if !shift && s.head != s.anchor {
                    s.range().end
                } else {
                    s.next()
                };
                extend(&mut s, at, shift);
            }
            InputEdit::Home(shift) => extend(&mut s, 0, shift),
            InputEdit::End(shift) => {
                let len = s.value.len();
                extend(&mut s, len, shift);
            }
            InputEdit::SelectAll => {
                s.anchor = 0;
                s.head = s.value.len();
            }
            InputEdit::Select(display_byte, shift) => {
                let at = s.display_position(display_byte);
                s.preedit.zeroize();
                extend(&mut s, at, shift);
            }
            InputEdit::SelectValue(value_byte, shift) => {
                let at = s.value_position(value_byte);
                s.preedit.zeroize();
                extend(&mut s, at, shift);
            }
            InputEdit::SelectRange(anchor, head) => {
                s.anchor = s.display_position(anchor);
                s.head = s.display_position(head);
                s.preedit.zeroize();
            }
            InputEdit::SelectWord { at, extend_from } => s.select_unit(at, false, extend_from),
            InputEdit::SelectParagraph { at, extend_from } => s.select_unit(at, true, extend_from),
            InputEdit::DeleteSurrounding(before, after) => s.delete_surrounding(before, after),
            InputEdit::Submit => s.submitted = s.submitted.saturating_add(1),
        }
        s.revision = next_revision();
        if before != s.value_revision || had_preedit || !s.preedit.is_empty() {
            s.layout_revision = s.revision;
        }
    }
}
impl State {
    fn insert(&mut self, value: &str, time: Option<Duration>, max_length: usize) {
        let filtered = filter_input(value, self.multiline);
        let range = self.range();
        let value = if max_length == 0 {
            filtered.as_str()
        } else {
            let occupied = if let Some(visual) = &self.visual {
                self.value.encode_utf16().count()
                    - visual
                        .ranges
                        .iter()
                        .map(|r| self.value[r.clone()].encode_utf16().count())
                        .sum::<usize>()
            } else {
                self.value[..range.start].encode_utf16().count()
                    + self.value[range.end..].encode_utf16().count()
            };
            let mut available = max_length.saturating_sub(occupied);
            let end = filtered
                .char_indices()
                .find_map(|(offset, ch)| match available.checked_sub(ch.len_utf16()) {
                    Some(left) => {
                        available = left;
                        None
                    }
                    None => Some(offset),
                })
                .unwrap_or(filtered.len());
            &filtered[..end]
        };
        let typing = time.filter(|_| range.is_empty() && filtered.chars().count() == 1);
        if self.has_visual_range() {
            self.replace_visual(value);
        } else {
            self.replace_recorded(range, value, typing);
        }
        self.preedit.zeroize();
    }

    fn select_unit(&mut self, at: usize, paragraph: bool, extend_from: Option<(usize, usize)>) {
        let at = self.display_position(at);
        let range = if self.secret {
            0..self.value.len()
        } else if paragraph {
            let mut start = 0;
            let mut end = self.value.len();
            for (byte, grapheme) in self.value.grapheme_indices(true) {
                if hard_separator(grapheme) {
                    if byte >= at {
                        end = byte + grapheme.len();
                        break;
                    }
                    start = byte + grapheme.len();
                }
            }
            start..end
        } else {
            self.word_at(at)
        };
        if let Some((start, end)) = extend_from {
            let start = self.display_position(start);
            let end = self.display_position(end);
            if at < start {
                self.anchor = end;
                self.head = range.start;
            } else {
                self.anchor = start;
                self.head = range.end.max(end);
            }
        } else {
            self.anchor = range.start;
            self.head = range.end;
        }
        self.preedit.zeroize();
    }

    fn display_position(&self, byte: usize) -> usize {
        if self.secret {
            self.value
                .grapheme_indices(true)
                .nth(byte / 3)
                .map_or(self.value.len(), |(i, _)| i)
        } else {
            self.value_position(byte)
        }
    }

    fn value_position(&self, byte: usize) -> usize {
        if byte >= self.value.len() {
            self.value.len()
        } else {
            self.value
                .grapheme_indices(true)
                .map(|(i, _)| i)
                .take_while(|i| *i <= byte)
                .last()
                .unwrap_or(0)
        }
    }
    fn range(&self) -> Range<usize> {
        if let Some(v) = &self.visual {
            return v
                .ranges
                .first()
                .zip(v.ranges.last())
                .map_or(self.head..self.head, |(a, b)| a.start..b.end);
        }
        self.head.min(self.anchor)..self.head.max(self.anchor)
    }
    // MyGO ui/editor_navigation.go and internal/text/edit.go at
    // 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (licenses/MyGo-MIT.txt).
    fn backspace_start(&self) -> usize {
        use unicode_general_category::{GeneralCategory, get_general_category};
        let Some((at, last)) = self.value[..self.head].char_indices().next_back() else {
            return self.head;
        };
        // These are the Unicode Variation_Selector ranges, including Mongolian
        // free variation selectors. They belong to the preceding grapheme.
        let selector = matches!(last, '\u{180b}'..='\u{180d}' | '\u{180f}' | '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}');
        let separate_mark = matches!(
            get_general_category(last),
            GeneralCategory::NonspacingMark | GeneralCategory::SpacingMark
        );
        if !selector && (separate_mark || matches!(last, '\u{0e33}' | '\u{0eb3}')) {
            at
        } else {
            self.previous()
        }
    }

    fn previous(&self) -> usize {
        self.value[..self.head]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn next(&self) -> usize {
        self.value[self.head..]
            .grapheme_indices(true)
            .nth(1)
            .map_or(self.value.len(), |(i, _)| self.head + i)
    }
    fn replace_range(&mut self, range: Range<usize>, value: &str) {
        if &self.value[range.clone()] == value {
            self.head = range.start + value.len();
            self.anchor = self.head;
            return;
        }
        // A new zeroizing buffer avoids leaving removed secret bytes in capacity.
        let mut next = Zeroizing::new(String::with_capacity(self.value.len() + value.len()));
        next.push_str(&self.value[..range.start]);
        next.push_str(value);
        next.push_str(&self.value[range.end..]);
        self.head = range.start + value.len();
        self.anchor = self.head;
        self.value = next;
        self.value_revision = self.value_revision.saturating_add(1);
    }
}

fn filter_input(value: &str, multiline: bool) -> Zeroizing<String> {
    Zeroizing::new(
        value
            .chars()
            .filter(|ch| !ch.is_control() || (multiline && *ch == '\n'))
            .collect(),
    )
}

fn hard_separator(value: &str) -> bool {
    matches!(
        value,
        "\n" | "\r" | "\r\n" | "\u{85}" | "\u{2028}" | "\u{2029}"
    )
}
