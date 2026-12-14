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
        tokens: &[crate::SemanticToken],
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
            let runs = &overlay(styles.get(number).unwrap_or(&empty), tokens, start, end);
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

// Split only visible syntax runs. On large documents the syntax pass is
// disabled, so semantic tokens must also work without an underlying run.
fn overlay(
    base: &Arc<[TextRun]>,
    tokens: &[crate::SemanticToken],
    start: usize,
    end: usize,
) -> Arc<[TextRun]> {
    let first = tokens.partition_point(|t| t.range.end <= start);
    let last = tokens.partition_point(|t| t.range.start < end);
    if first >= last {
        return base.clone();
    }
    let mut out = Vec::new();
    let mut syntax = base.iter().peekable();
    let mut cursor = 0;
    let mut retain = |cursor: usize, to: usize, out: &mut Vec<TextRun>| {
        while let Some(run) = syntax.peek() {
            let range = cursor.max(run.range.start)..to.min(run.range.end);
            if !range.is_empty() {
                out.push(TextRun {
                    range,
                    ..(**run).clone()
                });
            }
            if run.range.end > to {
                break;
            }
            syntax.next();
        }
    };
    for t in &tokens[first..last] {
        let range = t.range.start.saturating_sub(start)..t.range.end.min(end) - start;
        retain(cursor, range.start, &mut out);
        cursor = range.end;
        out.push(TextRun {
            range,
            font_size: FONT,
            font_weight: 400.,
            font_italic: false,
            line_height: Some((LINE, false)),
            strikethrough: false,
            color: t.color,
        });
    }
    retain(cursor, end - start, &mut out);
    out.into()
}
