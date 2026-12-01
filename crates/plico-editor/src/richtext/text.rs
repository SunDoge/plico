// Adapted from MyGO ui/richtext/text.go. See crates/plico/third_party/README.md.
use super::sequence::{self, Tree, leaf};
use plico::{Align, Color};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{
    fmt,
    ops::Range,
    sync::{Arc, LazyLock},
};

pub const OBJECT_REPLACEMENT: char = '\u{fffc}';

/// An object that occupies one position in the text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    /// Optional local pixels, retained by document edits and omitted from portable metadata.
    #[serde(skip)]
    pub image: Option<Arc<plico_renderer::WidgetRasterImage>>,
    pub width: f32,
    pub height: f32,
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attributes {
    pub font: String,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub color: Option<Color>,
    pub background: Option<Color>,
    pub code: bool,
    pub link: String,
    pub tag: String,
    pub attachment: Option<Attachment>,
}

impl Attributes {
    pub fn bold(&self) -> bool {
        self.weight >= 600
    }

    pub(super) fn extending(&self) -> Self {
        let mut next = self.clone();
        next.code = false;
        next.link.clear();
        next.tag.clear();
        next.attachment = None;
        next
    }

    fn normalize(&mut self) {
        if !self.size.is_finite() || self.size < 0. {
            self.size = 0.;
        }
        self.weight = self.weight.min(1000);
        if let Some(attachment) = &mut self.attachment {
            if !attachment.width.is_finite() || attachment.width < 0. {
                attachment.width = 0.;
            }
            if !attachment.height.is_finite() || attachment.height < 0. {
                attachment.height = 0.;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListKind {
    #[default]
    None,
    Bullets,
    Numbers,
    Tasks,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParagraphStyle {
    pub heading: u8,
    pub list: ListKind,
    pub checked: bool,
    pub indent: u8,
    pub align: Align,
    pub quote: bool,
    pub quote_depth: u8,
    pub code_block: bool,
    pub id: String,
}

impl Default for ParagraphStyle {
    fn default() -> Self {
        Self {
            heading: 0,
            list: ListKind::None,
            checked: false,
            indent: 0,
            align: Align::Start,
            quote: false,
            quote_depth: 0,
            code_block: false,
            id: String::new(),
        }
    }
}

impl ParagraphStyle {
    fn normalize(&mut self) {
        self.heading = self.heading.min(6);
        self.indent = self.indent.min(8);
        self.checked &= self.list == ListKind::Tasks;
        if !matches!(self.align, Align::Start | Align::Center | Align::End) {
            self.align = Align::Start;
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub text: String,
    pub attributes: Attributes,
}

impl Run {
    pub fn new(text: impl Into<String>, attributes: Attributes) -> Self {
        Self {
            text: text.into(),
            attributes,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Paragraph {
    pub style: ParagraphStyle,
    pub runs: Vec<Run>,
    /// Attributes of the ending newline or final insertion position.
    /// When omitted these are derived from the last run.
    pub end_attributes: Option<Attributes>,
}

impl Paragraph {
    pub fn len(&self) -> usize {
        self.runs.iter().map(|run| run.text.chars().count()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.runs.iter().all(|run| run.text.is_empty())
    }

    fn end(&self) -> &Attributes {
        self.end_attributes
            .as_ref()
            .expect("normalized paragraph has end attributes")
    }

    fn attributes_at(&self, mut offset: usize) -> &Attributes {
        for run in &self.runs {
            let len = run.text.chars().count();
            if offset < len {
                return &run.attributes;
            }
            offset -= len;
        }
        self.end()
    }

    fn append_range(&self, range: Range<usize>, runs: &mut Vec<Run>) {
        self.for_each_run(range, |text, attributes| push_run(runs, text, attributes));
    }

    fn for_each_run(&self, range: Range<usize>, mut visit: impl FnMut(&str, &Attributes)) {
        let mut start = 0;
        for run in &self.runs {
            let end = start + run.text.chars().count();
            let lo = range.start.max(start);
            let hi = range.end.min(end);
            if lo < hi {
                visit(
                    &run.text[byte_at(&run.text, lo - start)..byte_at(&run.text, hi - start)],
                    &run.attributes,
                );
            }
            if end >= range.end {
                break;
            }
            start = end;
        }
    }
}

fn byte_at(text: &str, offset: usize) -> usize {
    text.char_indices()
        .nth(offset)
        .map_or(text.len(), |(byte, _)| byte)
}

fn push_run(runs: &mut Vec<Run>, text: &str, attributes: &Attributes) {
    if text.is_empty() {
        return;
    }
    if attributes.attachment.is_none()
        && let Some(last) = runs.last_mut()
        && last.attributes == *attributes
    {
        last.text.push_str(text);
    } else {
        runs.push(Run::new(text, attributes.clone()));
    }
}

fn push_attachment_runs(runs: &mut Vec<Run>, text: &str, attributes: &Attributes) {
    if attributes.attachment.is_none() {
        push_run(runs, text, attributes);
        return;
    }
    let mut plain = attributes.clone();
    plain.attachment = None;
    let mut start = 0;
    for (byte, _) in text.match_indices(OBJECT_REPLACEMENT) {
        push_run(runs, &text[start..byte], &plain);
        start = byte + OBJECT_REPLACEMENT.len_utf8();
        push_run(runs, &text[byte..start], attributes);
    }
    push_run(runs, &text[start..], &plain);
}

/// Immutable attributed text. Offsets count Unicode scalar values, including
/// newlines. Clones are constant-time snapshots, and edits share paragraphs
/// outside their range.
#[derive(Clone)]
pub struct Text(Tree);

impl Default for Text {
    fn default() -> Self {
        static EMPTY: LazyLock<Tree> = LazyLock::new(|| {
            leaf(Paragraph {
                end_attributes: Some(Attributes::default()),
                ..Paragraph::default()
            })
        });
        Self(EMPTY.clone())
    }
}

impl Text {
    pub fn new(text: impl Into<String>) -> Self {
        Self::from_paragraphs([Paragraph {
            runs: vec![Run::new(text, Attributes::default())],
            ..Paragraph::default()
        }])
    }

    pub fn from_paragraphs(paragraphs: impl IntoIterator<Item = Paragraph>) -> Self {
        let mut leaves = Vec::new();
        for paragraph in paragraphs {
            let Paragraph {
                mut style,
                runs,
                end_attributes,
            } = paragraph;
            style.normalize();
            let mut output = Vec::new();
            let mut end = Attributes::default();
            for Run {
                text,
                mut attributes,
            } in runs
            {
                attributes.normalize();
                end = attributes.extending();
                for (index, part) in text.split('\n').enumerate() {
                    if index > 0 {
                        leaves.push(leaf(Paragraph {
                            style: style.clone(),
                            runs: std::mem::take(&mut output),
                            end_attributes: Some(end.clone()),
                        }));
                        style.id.clear();
                    }
                    push_attachment_runs(&mut output, part, &attributes);
                }
            }
            let mut end = end_attributes.unwrap_or(end);
            end.attachment = None;
            end.normalize();
            leaves.push(leaf(Paragraph {
                style,
                runs: output,
                end_attributes: Some(end),
            }));
        }
        sequence::build(&leaves).map_or_else(Self::default, Self)
    }

    pub fn len(&self) -> usize {
        self.0.runes - 1
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn paragraph_count(&self) -> usize {
        self.0.count
    }

    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn paragraph(&self, index: usize) -> Option<&Paragraph> {
        self.0.get(index)
    }

    pub fn paragraphs(&self) -> impl ExactSizeIterator<Item = &Paragraph> {
        self.paragraphs_in(0..self.paragraph_count())
    }

    pub(super) fn paragraphs_in(
        &self,
        range: Range<usize>,
    ) -> impl ExactSizeIterator<Item = &Paragraph> {
        self.0.range(range.start, range.end)
    }

    pub fn paragraph_range(&self, offset: usize) -> Range<usize> {
        let (_, start, paragraph) = self.locate(offset);
        start..start + paragraph.len()
    }

    pub fn attributes_at(&self, offset: usize) -> &Attributes {
        let offset = offset.min(self.len());
        let (_, start, paragraph) = self.locate(offset);
        paragraph.attributes_at(offset - start)
    }

    pub fn paragraph_style_at(&self, offset: usize) -> &ParagraphStyle {
        &self.locate(offset).2.style
    }

    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for (index, paragraph) in self.paragraphs().enumerate() {
            if index != 0 {
                out.push('\n');
            }
            for run in &paragraph.runs {
                if let Some(attachment) = &run.attributes.attachment {
                    out.push_str(&attachment.name);
                } else {
                    out.push_str(&run.text);
                }
            }
        }
        out
    }

    pub(super) fn utf16_offset(&self, scalar: usize) -> usize {
        self.0.boundary(scalar.min(self.len()), false).1
    }
    pub(super) fn utf16_boundary(&self, units: usize) -> (usize, usize) {
        self.0.boundary(units.min(self.0.units - 1), true)
    }

    pub(super) fn locate(&self, offset: usize) -> (usize, usize, &Paragraph) {
        self.0.locate(offset.min(self.len()))
    }

    pub(super) fn leaf_at(&self, index: usize) -> (usize, &Tree) {
        sequence::leaf_at(&self.0, index)
    }

    pub(super) fn paragraph_span(&self, range: Range<usize>) -> Range<usize> {
        let first = self.locate(range.start).0;
        let (last, start, _) = self.locate(range.end);
        let ends_at_start = range.start < range.end && last > first && range.end == start;
        first..last + usize::from(!ends_at_start)
    }

    pub(super) fn for_each_selected_run(
        &self,
        range: Range<usize>,
        mut visit: impl FnMut(&Attributes),
    ) {
        let (first, mut start, _) = self.locate(range.start);
        let (last, _, _) = self.locate(range.end);
        for paragraph in self.0.range(first, last + 1) {
            let len = paragraph.len();
            paragraph.for_each_run(
                range.start.saturating_sub(start)..range.end.saturating_sub(start).min(len),
                |_, attributes| visit(attributes),
            );
            start += len + 1;
        }
    }

    pub fn slice(&self, range: Range<usize>) -> Self {
        let range = range.start.min(self.len())..range.end.min(self.len());
        if range.is_empty() {
            return Self::default();
        }
        let (first, mut start, _) = self.locate(range.start);
        let (last, _, _) = self.locate(range.end);
        let leaves: Vec<_> = self
            .0
            .range(first, last + 1)
            .map(|paragraph| {
                let len = paragraph.len();
                let mut runs = Vec::new();
                paragraph.append_range(
                    range.start.saturating_sub(start)..range.end.saturating_sub(start).min(len),
                    &mut runs,
                );
                start += len + 1;
                leaf(Paragraph {
                    style: paragraph.style.clone(),
                    runs,
                    end_attributes: paragraph.end_attributes.clone(),
                })
            })
            .collect();
        Self(sequence::build(&leaves).unwrap())
    }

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
        first.append_range(0..prefix, &mut head);
        let mut incoming = fragment.paragraphs();
        let leading = incoming.next().unwrap();
        for run in &leading.runs {
            push_run(&mut head, &run.text, &run.attributes);
        }
        let mut leaves = Vec::with_capacity(fragment.paragraph_count());
        if incoming.len() == 0 {
            last.append_range(suffix..last.len(), &mut head);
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
            leaves.push(leaf(Paragraph {
                style,
                runs: head,
                end_attributes: last.end_attributes.clone(),
            }));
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
            leaves.push(leaf(Paragraph {
                style,
                runs: head,
                end_attributes: leading.end_attributes.clone(),
            }));
            while incoming.len() > 1 {
                let mut paragraph = incoming.next().unwrap().clone();
                paragraph.style.id.clear();
                leaves.push(leaf(paragraph));
            }
            let trailing = incoming.next().unwrap();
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
            last.append_range(suffix..last.len(), &mut runs);
            leaves.push(leaf(Paragraph {
                style,
                runs,
                end_attributes: last.end_attributes.clone(),
            }));
        }
        Self(sequence::replace(
            &self.0,
            first_index,
            last_index - first_index + 1,
            &leaves,
        ))
    }

    pub fn format(&self, range: Range<usize>, mut update: impl FnMut(&mut Attributes)) -> Self {
        let range = range.start.min(self.len())..range.end.min(self.len());
        if range.is_empty() {
            return self.clone();
        }
        let (first, mut start, _) = self.locate(range.start);
        let last = if range.end == self.len() {
            self.paragraph_count()
        } else {
            self.paragraph_span(range.clone()).end
        };
        self.update_paragraphs(first..last, |paragraph| {
            let len = paragraph.len();
            let from = range.start.saturating_sub(start);
            let to = range.end.saturating_sub(start).min(len);
            let mut runs = Vec::new();
            paragraph.append_range(0..from, &mut runs);
            paragraph.for_each_run(from..to, |text, attributes| {
                let mut attributes = attributes.clone();
                let attachment = attributes.attachment.clone();
                update(&mut attributes);
                attributes.attachment = attachment;
                attributes.normalize();
                push_run(&mut runs, text, &attributes);
            });
            paragraph.append_range(to..len, &mut runs);
            let mut end = paragraph.end().clone();
            if range.end > start + len || range.end == self.len() && start + len == self.len() {
                update(&mut end);
                end.attachment = None;
                end.normalize();
            }
            start += len + 1;
            Paragraph {
                style: paragraph.style.clone(),
                runs,
                end_attributes: Some(end),
            }
        })
    }

    pub fn format_paragraphs(
        &self,
        range: Range<usize>,
        update: impl FnMut(&mut ParagraphStyle),
    ) -> Self {
        let range =
            range.start.min(range.end).min(self.len())..range.start.max(range.end).min(self.len());
        self.format_paragraph_indices(self.paragraph_span(range), update)
    }

    pub(super) fn format_paragraph_indices(
        &self,
        range: Range<usize>,
        mut update: impl FnMut(&mut ParagraphStyle),
    ) -> Self {
        self.update_paragraphs(range, |paragraph| {
            let mut paragraph = paragraph.clone();
            update(&mut paragraph.style);
            paragraph.style.normalize();
            paragraph
        })
    }

    fn update_paragraphs(
        &self,
        range: Range<usize>,
        mut update: impl FnMut(&Paragraph) -> Paragraph,
    ) -> Self {
        let mut changed = false;
        let leaves: Vec<_> = self
            .0
            .range(range.start, range.end)
            .map(|paragraph| {
                let updated = update(paragraph);
                changed |= updated != *paragraph;
                leaf(updated)
            })
            .collect();
        if changed {
            Self(sequence::replace(
                &self.0,
                range.start,
                range.len(),
                &leaves,
            ))
        } else {
            self.clone()
        }
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, paragraph) in self.paragraphs().enumerate() {
            if index != 0 {
                f.write_str("\n")?;
            }
            for run in &paragraph.runs {
                f.write_str(&run.text)?;
            }
        }
        Ok(())
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.paragraphs()).finish()
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        self.same(other)
            || (self.len() == other.len()
                && self.paragraph_count() == other.paragraph_count()
                && self.paragraphs().eq(other.paragraphs()))
    }
}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.paragraph_count()))?;
        for paragraph in self.paragraphs() {
            seq.serialize_element(paragraph)?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<Paragraph>::deserialize(deserializer).map(Self::from_paragraphs)
    }
}
