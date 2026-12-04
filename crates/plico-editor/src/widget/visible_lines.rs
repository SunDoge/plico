//! Retain layouts for visible lines across edits and viewport movement.
//! Based on the visible-line retention in MyGO revision
//! 5afe1fdb564c52bb2da60fc613d209aa662f06a8.

use super::*;
use floem_editor_core::buffer::Buffer;
use std::{ops::Range, slice::Iter};

pub(super) struct ShapedLine {
    pub(super) number: usize,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) text: Arc<str>,
    pub(super) layout: Arc<Layout<[u8; 4]>>,
    pub(super) number_layout: Arc<Layout<[u8; 4]>>,
    runs: Arc<[TextRun]>,
}

#[derive(Default)]
pub(super) struct VisibleLines {
    lines: Vec<ShapedLine>,
    previous: Vec<ShapedLine>,
    text_generation: Option<usize>,
}

impl VisibleLines {
    pub(super) fn matches(&self, text: &TextContext, count: usize) -> bool {
        self.text_generation == Some(text.cache_generation()) && self.len() == count
    }

    pub(super) fn len(&self) -> usize {
        self.lines.len()
    }

    pub(super) fn iter(&self) -> Iter<'_, ShapedLine> {
        self.lines.iter()
    }

    pub(super) fn refresh(
        &mut self,
        text: &mut TextContext,
        buffer: &Buffer,
        numbers: Range<usize>,
        styles: &[Arc<[TextRun]>],
        family: &Arc<str>,
    ) {
        if self.text_generation != Some(text.cache_generation()) {
            self.lines.clear();
            self.text_generation = Some(text.cache_generation());
        }
        std::mem::swap(&mut self.previous, &mut self.lines);
        let first = self.previous.first().map(|line| line.number);
        let empty = Arc::from([]);
        for number in numbers {
            let prior = first
                .and_then(|first| number.checked_sub(first))
                .and_then(|index| self.previous.get(index));
            let start = buffer.offset_of_line(number);
            let content = buffer.line_content(number);
            let content = content.trim_end_matches(['\r', '\n']);
            let end = start + content.len();
            let runs = styles.get(number).unwrap_or(&empty);
            let (value, layout) = if let Some(prior) =
                prior.filter(|prior| &*prior.text == content && prior.runs == *runs)
            {
                (prior.text.clone(), prior.layout.clone())
            } else {
                let value: Arc<str> = Arc::from(content);
                let layout = CodeEditor::shape(
                    text,
                    value.clone(),
                    runs.clone(),
                    family,
                    [216, 222, 233, 255],
                );
                (value, layout)
            };
            let number_layout = prior.map_or_else(
                || {
                    CodeEditor::shape(
                        text,
                        Arc::from((number + 1).to_string()),
                        empty.clone(),
                        family,
                        [110, 124, 145, 255],
                    )
                },
                |prior| prior.number_layout.clone(),
            );
            self.lines.push(ShapedLine {
                number,
                start,
                end,
                text: value,
                layout,
                number_layout,
                runs: runs.clone(),
            });
        }
        self.previous.clear();
    }
}

impl<'a> IntoIterator for &'a VisibleLines {
    type Item = &'a ShapedLine;
    type IntoIter = Iter<'a, ShapedLine>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests;
