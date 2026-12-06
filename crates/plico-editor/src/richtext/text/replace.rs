use super::{Attributes, Paragraph, Run, Text, leaf, push_run, sequence};
use std::ops::Range;

impl Text {
    pub fn replace_string(
        &self,
        range: Range<usize>,
        text: impl Into<String>,
        attributes: Attributes,
    ) -> Self {
        let style = self.paragraph_style_at(range.start.min(range.end)).clone();
        let fragment = Self::from_paragraphs([Paragraph {
            style,
            runs: vec![Run::new(text, attributes)],
            end_attributes: None,
        }]);
        self.replace(range, &fragment)
    }

    /// Replace a rune range. A joined paragraph takes the style of its
    /// first remaining text. IDs follow existing text and never come from
    /// the inserted fragment.
    pub fn replace(&self, range: Range<usize>, fragment: &Self) -> Self {
        let start = range.start.min(range.end).min(self.len());
        let end = range.start.max(range.end).min(self.len());
        if start == end && fragment.is_empty() {
            return self.clone();
        }
        let (first_index, first_start, first) = self.locate(start);
        let (last_index, last_start, last) = self.locate(end);
        let prefix = start - first_start;
        let suffix = end - last_start;
        let mut head = Vec::new();
        self.leaf_at(first_index)
            .1
            .visit_text(0..prefix, |text, attrs| push_run(&mut head, text, attrs));
        let last_node = self.leaf_at(last_index).1;
        let leading = fragment.paragraph(0).unwrap();
        for run in &leading.runs {
            push_run(&mut head, &run.text, &run.attributes);
        }
        if fragment.paragraph_count() == 1 {
            last_node.visit_text(suffix..last_node.runes - 1, |text, attrs| {
                push_run(&mut head, text, attrs)
            });
            let mut style = if prefix > 0 {
                first.style.clone()
            } else if !leading.is_empty() {
                leading.style.clone()
            } else {
                last.style.clone()
            };
            style.id = if prefix > 0 || !leading.is_empty() {
                &first.style.id
            } else {
                &last.style.id
            }
            .clone();
            let replacement = leaf(Paragraph {
                style,
                runs: head,
                end_attributes: last.end_attributes.clone(),
            });
            Self(sequence::replace(
                &self.0,
                first_index,
                last_index - first_index + 1,
                &[replacement],
            ))
        } else {
            let moved = first_index == last_index && prefix == 0;
            let mut style = if prefix > 0 {
                first.style.clone()
            } else {
                leading.style.clone()
            };
            style.id = if moved {
                String::new()
            } else {
                first.style.id.clone()
            };
            let left = leaf(Paragraph {
                style,
                runs: head,
                end_attributes: leading.end_attributes.clone(),
            });
            let trailing = fragment.paragraph(fragment.paragraph_count() - 1).unwrap();
            let mut style = if trailing.is_empty() {
                last.style.clone()
            } else {
                trailing.style.clone()
            };
            style.id = if first_index != last_index || moved {
                last.style.id.clone()
            } else {
                String::new()
            };
            let mut runs = trailing.runs.clone();
            last_node.visit_text(suffix..last_node.runes - 1, |text, attrs| {
                push_run(&mut runs, text, attrs)
            });
            let right = leaf(Paragraph {
                style,
                runs,
                end_attributes: last.end_attributes.clone(),
            });
            Self(sequence::paste(
                &self.0,
                first_index..last_index + 1,
                &fragment.0,
                left,
                right,
            ))
        }
    }
}
