use floem_editor_core::{
    buffer::{Buffer, InvalLines, rope_text::RopeText},
    cursor::{CursorAffinity, CursorMode},
    editor::EditType,
    line_ending::LineEnding,
    selection::Selection,
    xi_rope::Rope,
};
use std::{
    collections::VecDeque,
    ops::Range,
    sync::{Arc, Mutex},
};

const EDIT_HISTORY: usize = 128;

#[derive(Clone)]
pub(crate) struct LineChange {
    pub before: Range<usize>,
    pub after_end: usize,
}

pub(crate) struct DocumentSnapshot {
    pub revision: u64,
    pub text: Rope,
    pub change: Option<LineChange>,
}

impl LineChange {
    fn extend(&mut self, next: &Self) {
        self.before.start = self.before.start.min(next.before.start);
        self.before.end += next.before.end.saturating_sub(self.after_end);
        let end = self.after_end.max(next.before.end);
        self.after_end = end - next.before.end + next.after_end;
    }

    pub fn shift_after(&self, line: usize) -> usize {
        line - self.before.end + self.after_end
    }
}

/// Shared document identity. Cloning shares edits and undo history, not text copies.
/// This host-owned handle is not serialized across a reload boundary.
#[derive(Clone)]
pub struct CodeEditorState(pub(crate) Arc<Mutex<Document>>);
pub(crate) struct Document {
    pub buffer: Buffer,
    pub anchor: usize,
    pub head: usize,
    pub revision: u64,
    changes: VecDeque<LineChange>,
    pub index: crate::index::Index,
    pub semantic: Vec<crate::SemanticToken>,
    pub generation: u64,
}
impl CodeEditorState {
    pub fn new(text: &str) -> Self {
        Self(Arc::new(Mutex::new(Document {
            buffer: Buffer::new(text),
            anchor: 0,
            head: 0,
            revision: 0,
            changes: VecDeque::new(),
            index: Default::default(),
            semantic: Vec::new(),
            generation: 0,
        })))
    }
    /// Explicit text export. Rendering and ordinary edits do not call this.
    pub fn text(&self) -> String {
        self.0.lock().unwrap().buffer.to_string()
    }
    pub fn revision(&self) -> u64 {
        self.0.lock().unwrap().revision
    }
    pub(crate) fn snapshot_since(&self, revision: Option<u64>) -> Option<DocumentSnapshot> {
        let d = self.0.lock().unwrap();
        if revision == Some(d.revision) {
            return None;
        }
        let change = revision
            .and_then(|since| d.revision.checked_sub(since))
            .filter(|&count| count <= d.changes.len() as u64)
            .and_then(|count| {
                let mut changes = d.changes.iter().skip(d.changes.len() - count as usize);
                let mut merged = changes.next()?.clone();
                for change in changes {
                    merged.extend(change);
                }
                Some(merged)
            });
        Some(DocumentSnapshot {
            revision: d.revision,
            text: d.buffer.text().clone(),
            change,
        })
    }

    pub(crate) fn line_ending(&self) -> LineEnding {
        self.0.lock().unwrap().buffer.line_ending()
    }

    /// Replace a review range as one undoable edit if it still belongs to this revision.
    pub(crate) fn replace_at_revision(
        &self,
        revision: u64,
        range: Range<usize>,
        replacement: &str,
    ) -> Option<u64> {
        let mut d = self.0.lock().unwrap();
        if d.revision != revision
            || range.start > range.end
            || !d.boundary(range.start)
            || !d.boundary(range.end)
        {
            return None;
        }
        if d.buffer.slice_to_cow(range.clone()) == replacement {
            return Some(d.revision);
        }
        let [anchor, head] = [d.anchor, d.head];
        let remap = |position: usize| {
            if position < range.start {
                position
            } else if position >= range.end {
                range.start + replacement.len() + (position - range.end)
            } else {
                range.start + replacement.len()
            }
        };
        let before = d.cursor();
        d.select(range.start, range.end);
        d.insert(replacement, EditType::Other);
        d.select(remap(anchor), remap(head));
        let after = d.cursor();
        d.buffer.set_cursor_before(before);
        d.buffer.set_cursor_after(after);
        Some(d.revision)
    }
    /// UTF-8 byte offsets, in anchor/head order.
    pub fn selection(&self) -> [usize; 2] {
        let d = self.0.lock().unwrap();
        [d.anchor, d.head]
    }

    pub(crate) fn caret_line(&self) -> usize {
        let d = self.0.lock().unwrap();
        d.buffer.line_of_offset(d.head)
    }
    /// Returns false for non-UTF-8 boundaries or offsets outside the document.
    pub fn select(&self, anchor: usize, head: usize) -> bool {
        let mut d = self.0.lock().unwrap();
        if !d.boundary(anchor) || !d.boundary(head) {
            return false;
        }
        d.select(anchor, head);
        true
    }
    pub fn insert(&self, text: &str) {
        self.0.lock().unwrap().insert(text, EditType::InsertChars);
    }
    pub fn undo(&self) -> bool {
        self.0.lock().unwrap().history(false)
    }
    pub fn redo(&self) -> bool {
        self.0.lock().unwrap().history(true)
    }
    pub fn selected_text(&self) -> String {
        let d = self.0.lock().unwrap();
        d.buffer.slice_to_cow(d.range()).into_owned()
    }
}
impl Default for CodeEditorState {
    fn default() -> Self {
        Self::new("")
    }
}
impl Document {
    fn record_change(&mut self, invalidated: InvalLines) {
        let start = invalidated.start_line;
        self.index.invalidate(
            start,
            invalidated.inval_count,
            invalidated.new_count,
            self.buffer.last_line() + 1,
        );
        self.semantic.clear();
        self.generation += 1;
        let before_end = if invalidated.old_text.is_empty() {
            0
        } else {
            start + invalidated.inval_count
        };
        let after_end = if self.buffer.is_empty() {
            0
        } else {
            start + invalidated.new_count
        };
        if self.changes.len() == EDIT_HISTORY {
            self.changes.pop_front();
        }
        self.changes.push_back(LineChange {
            before: start..before_end,
            after_end,
        });
        self.revision += 1;
    }
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }
    pub(crate) fn boundary(&self, offset: usize) -> bool {
        offset <= self.buffer.len()
            && (offset == self.buffer.len() || self.buffer.text().is_codepoint_boundary(offset))
    }
    fn cursor(&self) -> CursorMode {
        CursorMode::Insert(Selection::region(
            self.anchor,
            self.head,
            CursorAffinity::Forward,
        ))
    }
    pub fn select(&mut self, anchor: usize, head: usize) {
        self.buffer.reset_edit_type();
        self.anchor = anchor;
        self.head = head;
    }
    pub fn insert(&mut self, text: &str, kind: EditType) {
        if text.is_empty() && self.range().is_empty() {
            return;
        }
        let selection = Selection::region(self.anchor, self.head, CursorAffinity::Forward);
        let start = self.range().start;
        let before = self.cursor();
        let (_, delta, invalidated) = self.buffer.edit([(&selection, text)], kind);
        self.buffer.set_cursor_before(before);
        let (_, inserted) = delta.summary();
        self.head = start + inserted;
        self.anchor = self.head;
        self.buffer.set_cursor_after(self.cursor());
        self.record_change(invalidated);
    }
    pub(crate) fn commit_ime(
        &mut self,
        text: &str,
        selection: Option<plico::ImeCommitSelection>,
    ) -> bool {
        self.buffer.reset_edit_type();
        let before = self.revision;
        let start = if text.is_empty() && selection.is_some() {
            self.head
        } else {
            let start = self.range().start;
            self.insert(text, EditType::InsertChars);
            start
        };
        let changed = self.revision != before;
        if let Some([anchor, head]) =
            selection.and_then(|selection| selection.resolve(start..self.head))
            && self.boundary(anchor)
            && self.boundary(head)
        {
            self.select(anchor, head);
            if changed {
                self.buffer.set_cursor_after(self.cursor());
            }
        }
        self.buffer.reset_edit_type();
        changed
    }
    pub(crate) fn delete_ime_range(&mut self, offset: isize, length: usize) -> bool {
        let Some(start) = self.head.checked_add_signed(offset) else {
            return false;
        };
        let Some(end) = start.checked_add(length) else {
            return false;
        };
        if length == 0 || !self.boundary(start) || !self.boundary(end) {
            return false;
        }
        let before = self.cursor();
        let selection = Selection::region(start, end, CursorAffinity::Forward);
        self.buffer.reset_edit_type();
        let (_, _, invalidated) = self.buffer.edit([(&selection, "")], EditType::Other);
        let updated = |byte: usize| byte - byte.saturating_sub(start).min(length);
        self.anchor = updated(self.anchor);
        self.head = updated(self.head);
        self.buffer.set_cursor_before(before);
        self.buffer.set_cursor_after(self.cursor());
        self.record_change(invalidated);
        true
    }
    pub fn history(&mut self, redo: bool) -> bool {
        self.buffer.reset_edit_type();
        let change = if redo {
            self.buffer.do_redo()
        } else {
            self.buffer.do_undo()
        };
        let Some((_, _, invalidated, cursor)) = change else {
            return false;
        };
        if let Some(CursorMode::Insert(selection)) = cursor
            && let Some(region) = selection.regions().first()
        {
            self.anchor = region.start;
            self.head = region.end;
        }
        self.head = self.head.min(self.buffer.len());
        self.anchor = self.anchor.min(self.buffer.len());
        self.record_change(invalidated);
        true
    }
    pub fn delete(&mut self, backward: bool) -> bool {
        let before = self.cursor();
        if self.range().is_empty() {
            self.anchor = if backward {
                self.buffer.prev_grapheme_offset(self.head, 1, 0)
            } else {
                self.buffer
                    .next_grapheme_offset(self.head, 1, self.buffer.len())
            };
        }
        if self.range().is_empty() {
            return false;
        }
        self.insert("", EditType::Delete);
        self.buffer.set_cursor_before(before);
        true
    }
}
