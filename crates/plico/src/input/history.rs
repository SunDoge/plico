use super::State;
use std::{collections::VecDeque, ops::Range, time::Duration};
use zeroize::Zeroizing;

const MAX_STEPS: usize = 200;
const TYPING_GAP: Duration = Duration::from_secs(1);

/// Bounded timeline shared by text buffers (edits) and rich text (snapshots).
/// Steps before the cursor are undoable. A new edit discards the redo tail.
/// Undo and redo borrow a step in place, so neither allocates nor clones it.
#[derive(crate::Defaults)]
pub struct EditHistory<T> {
    steps: VecDeque<T>,
    cursor: usize,
    last_typing: Option<Duration>,
}

impl<T> EditHistory<T> {
    pub fn can_undo(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_redo(&self) -> bool {
        self.cursor < self.steps.len()
    }

    pub fn end_typing(&mut self) {
        self.last_typing = None;
    }

    /// Record an edit that actually changed the document. A timestamp joins
    /// adjacent typing less than one second apart. Pass None for a new step.
    /// The initializer runs only if a new step is needed.
    pub fn record(&mut self, typing: Option<Duration>, new: impl FnOnce() -> T) -> &mut T {
        let continues = typing
            .zip(self.last_typing)
            .and_then(|(now, previous)| now.checked_sub(previous))
            .is_some_and(|gap| gap < TYPING_GAP);
        self.steps.truncate(self.cursor);
        if !continues || self.steps.is_empty() {
            if self.steps.len() == MAX_STEPS {
                self.steps.pop_front();
            }
            self.steps.push_back(new());
            self.cursor = self.steps.len();
        }
        self.last_typing = typing;
        self.steps.back_mut().unwrap()
    }

    pub fn undo(&mut self) -> Option<&mut T> {
        self.cursor = self.cursor.checked_sub(1)?;
        self.end_typing();
        self.steps.get_mut(self.cursor)
    }

    pub fn redo(&mut self) -> Option<&mut T> {
        let step = self.steps.get_mut(self.cursor)?;
        self.cursor += 1;
        self.last_typing = None;
        Some(step)
    }
}

pub(super) type History = EditHistory<Step>;

struct Change {
    start: usize,
    removed: Zeroizing<String>,
    inserted: Zeroizing<String>,
}

pub(super) struct Step {
    changes: Vec<Change>,
    before: [usize; 2],
    before_visual: Option<super::visual::VisualSelection>,
    after: [usize; 2],
}

impl History {
    pub(super) fn update_selection_after(&mut self, selection: [usize; 2]) {
        if let Some(index) = self.cursor.checked_sub(1) {
            self.steps[index].after = selection;
        }
    }

    fn record_change(
        &mut self,
        change: Change,
        before: [usize; 2],
        after: [usize; 2],
        typing: Option<Duration>,
    ) {
        let step = self.record(typing, || Step {
            changes: Vec::new(),
            before,
            before_visual: None,
            after,
        });
        if let Some(last) = step.changes.last_mut()
            && change.removed.is_empty()
            && last.start + last.inserted.len() == change.start
        {
            last.inserted.push_str(&change.inserted);
        } else {
            step.changes.push(change);
        }
        step.after = after;
    }
}

impl State {
    pub(super) fn replace_recorded(
        &mut self,
        range: Range<usize>,
        value: &str,
        typing: Option<Duration>,
    ) {
        if !self.secret && !(range.is_empty() && value.is_empty()) {
            self.history.record_change(
                Change {
                    start: range.start,
                    removed: Zeroizing::new(self.value[range.clone()].to_owned()),
                    inserted: Zeroizing::new(value.to_owned()),
                },
                [self.head, self.anchor],
                [range.start + value.len(); 2],
                typing,
            );
        }
        self.visual = None;
        self.replace_range(range, value);
    }

    pub(super) fn replace_visual(&mut self, text: &str) {
        let visual = self.visual.take().unwrap();
        let before = [self.head, self.anchor];
        let mut changes = Vec::with_capacity(visual.ranges.len());
        for (i, range) in visual.ranges.iter().enumerate().rev() {
            let inserted = if i == 0 { text } else { "" };
            changes.push(Change {
                start: range.start,
                removed: Zeroizing::new(self.value[range.clone()].to_owned()),
                inserted: Zeroizing::new(inserted.to_owned()),
            });
            self.replace_range(range.clone(), inserted);
        }
        self.history.record(None, || Step {
            changes,
            before,
            before_visual: Some(visual),
            after: [self.head, self.anchor],
        });
    }

    /// Winit counts the two deletions outside the selection. Record them in
    /// right-to-left order so both ranges refer to the original document.
    pub(super) fn delete_surrounding(&mut self, before: usize, after: usize) {
        let selected = self.range();
        let left = self
            .value
            .floor_char_boundary(selected.start.saturating_sub(before))
            ..selected.start;
        let right = selected.end
            ..self
                .value
                .ceil_char_boundary(selected.end.saturating_add(after).min(self.value.len()));
        if left.is_empty() && right.is_empty() {
            return;
        }
        let before = [self.head, self.anchor];
        let after = before.map(|offset| offset - left.len());
        let mut changes = Vec::new();
        for range in [right, left] {
            if !range.is_empty() {
                if !self.secret {
                    changes.push(Change {
                        start: range.start,
                        removed: Zeroizing::new(self.value[range.clone()].to_owned()),
                        inserted: Default::default(),
                    });
                }
                self.replace_range(range, "");
            }
        }
        [self.head, self.anchor] = after;
        if !changes.is_empty() {
            self.history.record(None, || Step {
                changes,
                before,
                before_visual: None,
                after,
            });
        }
    }

    pub(super) fn delete_ime_range(&mut self, range: Range<usize>) {
        let before = [self.head, self.anchor];
        let after = before.map(|byte| byte - byte.saturating_sub(range.start).min(range.len()));
        self.history.record_change(
            Change {
                start: range.start,
                removed: Zeroizing::new(self.value[range.clone()].to_owned()),
                inserted: Default::default(),
            },
            before,
            after,
            None,
        );
        self.visual = None;
        self.replace_range(range, "");
        [self.head, self.anchor] = after;
    }

    pub(super) fn set_from_app(&mut self, value: &str) {
        self.visual = None;
        self.history.end_typing();
        if self.value.as_str() != value {
            self.history.steps.truncate(self.history.cursor);
            if let Some(step) = self.history.steps.back_mut() {
                let mut before = Zeroizing::new(self.value.to_string());
                for change in step.changes.iter().rev() {
                    before.replace_range(
                        change.start..change.start + change.inserted.len(),
                        &change.removed,
                    );
                }
                step.changes = vec![Change {
                    start: 0,
                    removed: before,
                    inserted: Zeroizing::new(value.to_owned()),
                }];
            }
        }
        self.replace_range(0..self.value.len(), value);
        self.history
            .update_selection_after([self.head, self.anchor]);
    }

    pub(super) fn take_back(&mut self, redo: bool) {
        self.history.end_typing();
        let mut apply = |start: usize, before: &str, after: &str| {
            super::replace_bytes(
                &mut self.value,
                &mut self.value_revision,
                start..start + before.len(),
                after,
            );
        };
        if redo {
            if let Some(step) = self.history.redo() {
                for change in &step.changes {
                    apply(change.start, &change.removed, &change.inserted);
                }
                self.visual = None;
                [self.head, self.anchor] = step.after;
            }
        } else if let Some(step) = self.history.undo() {
            for change in step.changes.iter().rev() {
                apply(change.start, &change.inserted, &change.removed);
            }
            self.visual = step.before_visual.clone();
            [self.head, self.anchor] = step.before;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InputEdit, TextBuffer};

    #[test]
    fn undo_groups_typing_and_restores_reversed_unicode_selection() {
        let text = TextBuffer::new();
        text.set("aé".to_owned().into());
        text.edit(InputEdit::SelectRange(3, 1));
        let type_at = |s: &str, ms| {
            text.edit_at(
                InputEdit::Type(s.to_owned().into()),
                Duration::from_millis(ms),
            );
        };
        type_at("x", 0);
        type_at("y", 150);
        text.edit_at(InputEdit::Backspace, Duration::from_millis(200));
        type_at("中", 300);
        type_at("!", 1300);
        assert_eq!(text.text().as_deref(), Some("ax中!"));
        text.edit(InputEdit::Undo);
        assert_eq!(text.text().as_deref(), Some("ax中"));
        text.edit(InputEdit::Undo);
        assert_eq!(text.text().as_deref(), Some("ax"));
        text.edit(InputEdit::Undo);
        assert_eq!(text.text().as_deref(), Some("aé"));
        assert_eq!(text.selection_bytes(), (1, 3));
        assert!(!text.can_undo());
        for _ in 0..3 {
            assert!(text.can_redo());
            text.edit(InputEdit::Redo);
        }
        assert_eq!(text.text().as_deref(), Some("ax中!"));
        assert!(!text.can_redo());
    }

    #[test]
    fn app_normalization_folds_into_the_last_edit_and_secret_transition_erases_history() {
        let text = TextBuffer::new();
        text.set("prefix".to_owned().into());
        assert!(!text.can_undo());
        text.edit(InputEdit::Insert("a".to_owned().into()));
        text.set("PREFIX A".to_owned().into());
        text.set("PREFIX A!".to_owned().into());
        text.edit(InputEdit::Undo);
        assert_eq!(text.text().as_deref(), Some("prefix"));
        text.edit(InputEdit::Redo);
        assert_eq!(text.text().as_deref(), Some("PREFIX A!"));
        text.edit(InputEdit::Undo);
        text.edit(InputEdit::Insert("b".to_owned().into()));
        assert!(!text.can_redo());
        text.set_secret(true);
        text.edit(InputEdit::Insert("c".to_owned().into()));
        assert!(!text.can_undo());
        text.set_secret(false);
        text.edit(InputEdit::Undo);
        assert_eq!(text.text().as_deref(), Some("prefixbc"));
        text.edit(InputEdit::Insert("d".to_owned().into()));
        drop(text.take());
        assert!(!text.can_undo());
    }

    #[test]
    fn hard_limit_keeps_only_the_most_recent_edits() {
        let text = TextBuffer::new();
        for _ in 0..MAX_STEPS + 3 {
            text.edit(InputEdit::Insert("x".to_owned().into()));
        }
        for _ in 0..MAX_STEPS {
            text.edit(InputEdit::Undo);
        }
        assert_eq!(text.text().as_deref(), Some("xxx"));
        assert!(!text.can_undo());
    }
}
