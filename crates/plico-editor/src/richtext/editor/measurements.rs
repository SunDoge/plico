use super::{Measured, RichTextEditor, Text};
use std::{ops::Range, sync::Arc};

impl RichTextEditor {
    /// Equal-size edits keep paragraph indices and the height index intact.
    pub(super) fn update_measured(&mut self, shown: &Text, text: &Text) {
        let mut invalid = Vec::new();
        let mut checked = 0;
        // Adjacent code paragraphs can gain or lose edge spacing even when
        // their own text and attributes have not changed.
        let neighbors = |range: &Range<usize>| range.start.saturating_sub(1)..range.end + 1;
        shown.changed_paragraphs(
            text,
            |range| self.measured.range(neighbors(range)).next().is_some(),
            |range| {
                let range = neighbors(&range);
                for (&index, old) in self.measured.range(range.start.max(checked)..range.end) {
                    if !valid_measurement(shown, text, index, old) {
                        invalid.push(index);
                    }
                }
                checked = range.end;
            },
        );
        for index in invalid {
            let height = self.measured.remove(&index).unwrap().height;
            self.heights.set(index, Some(height), None);
            self.shaped_indices.remove(&index);
        }
    }

    pub(super) fn rebuild_measured(&mut self, shown: Option<&Text>, text: &Text, resized: bool) {
        if let Some(shown) = shown {
            self.measured.retain(|&index, old| {
                valid_measurement(shown, text, index, old)
                    && (!resized || rewrap(old, text, index, self.layout_width, self.theme))
            });
        } else {
            self.measured.clear();
        }
        self.reset_height_index(text);
    }

    pub(super) fn splice_measured(
        &mut self,
        shown: &Text,
        text: &Text,
        resized: bool,
        (anchor, offset): (usize, f64),
    ) -> (usize, f64) {
        let (prefix, suffix) = shown.shared_paragraph_edges(text);
        let old_end = shown.paragraph_count() - suffix;
        let new_end = text.paragraph_count() - suffix;

        let mut replaced = self.measured.split_off(&prefix);
        let mut tail = replaced.split_off(&old_end);
        drop(replaced);
        if let Some(last) = prefix.checked_sub(1)
            && code_neighbors(shown, last) != code_neighbors(text, last)
        {
            self.measured.remove(&last);
        }
        // Code blocks depend on their immediate neighbors, and a heading
        // at the beginning of the document has no leading space.
        if suffix > 0
            && (code_neighbors(shown, old_end) != code_neighbors(text, new_end)
                || (old_end == 0 || new_end == 0)
                    && text.paragraph(new_end).unwrap().style.heading > 0)
        {
            tail.remove(&old_end);
        }
        self.measured.extend(
            tail.into_iter()
                .map(|(index, old)| (new_end + (index - old_end), old)),
        );
        if resized {
            self.measured
                .retain(|&index, old| rewrap(old, text, index, self.layout_width, self.theme));
        }
        self.reset_height_index(text);

        if anchor < prefix || prefix == 0 && suffix == 0 {
            (anchor, offset)
        } else if anchor >= old_end {
            (new_end + (anchor - old_end), offset)
        } else {
            (prefix, if anchor == prefix { offset } else { 0. })
        }
    }

    fn reset_height_index(&mut self, text: &Text) {
        self.heights.reset(
            text.paragraph_count(),
            f32::from(self.theme.metrics.font_size) * 1.4,
        );
        self.shaped_indices.clear();
        for (&index, old) in &self.measured {
            self.heights.set(index, None, Some(old.height));
            if old.shaped.is_some() {
                self.shaped_indices.insert(index);
            }
        }
    }
}

fn rewrap(old: &mut Measured, text: &Text, index: usize, width: f32, theme: plico::Theme) -> bool {
    let Some(shaped) = &mut old.shaped else {
        return false;
    };
    shaped.rewrap(width, &text.paragraph(index).unwrap().style, theme);
    old.height = shaped.height;
    true
}

fn valid_measurement(shown: &Text, text: &Text, index: usize, old: &Measured) -> bool {
    index < text.paragraph_count()
        && Arc::ptr_eq(&old.leaf, text.leaf_at(index).1)
        && code_neighbors(shown, index) == code_neighbors(text, index)
}

fn code_neighbors(text: &Text, index: usize) -> (bool, bool) {
    (
        index
            .checked_sub(1)
            .and_then(|i| text.paragraph(i))
            .is_some_and(|p| p.style.code_block),
        text.paragraph(index + 1)
            .is_some_and(|p| p.style.code_block),
    )
}
