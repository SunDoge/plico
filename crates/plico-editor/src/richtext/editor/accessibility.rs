// Accessible formatting and selection follow MyGO ui/richtext/view.go::access.
use super::{
    RichTextEditor, Shaped, Text,
    layout::{TextLayout, rgba},
};
use crate::richtext::{Attributes, Paragraph, ParagraphStyle};
use plico::Theme;
use plico_renderer::{
    platform::accessibility::{
        SemanticText, SemanticTextAttachment, SemanticTextGeometry, SemanticTextLayout,
        SemanticTextLink, SemanticTextRun,
    },
    text::DEFAULT_UI_FONT_FAMILY,
};
use std::{
    collections::HashMap,
    ops::Range,
    sync::{Arc, Weak},
};
use unicode_segmentation::UnicodeSegmentation;

#[cfg(test)]
#[path = "accessibility_tests.rs"]
mod tests;

pub(super) struct CachedText {
    document: Text,
    theme: Theme,
    runs: Arc<[SemanticTextRun]>,
    paragraphs: Vec<Range<usize>>,
    visual: HashMap<usize, CachedVisual>,
}

struct CachedVisual {
    layout: Weak<TextLayout>,
    runs: Arc<[SemanticTextRun]>,
}

impl RichTextEditor {
    pub(super) fn semantic_text(&self) -> SemanticText {
        let (document, revision, selection) = self.document.accessibility_snapshot();
        let mut cache = self.accessibility_text.borrow_mut();
        let cached = match cache.as_mut() {
            Some(cached) if cached.theme == self.theme && cached.document.same(&document) => cached,
            _ => {
                let mut runs = Vec::new();
                let mut paragraphs = Vec::new();
                let mut start = 0;
                for (index, paragraph) in document.paragraphs().enumerate() {
                    let first = runs.len();
                    append_paragraph(
                        &mut runs,
                        paragraph,
                        &mut start,
                        index + 1 < document.paragraph_count(),
                        self.theme,
                        None,
                    );
                    paragraphs.push(first..runs.len());
                }
                cache.insert(CachedText {
                    document,
                    theme: self.theme,
                    runs: runs.into(),
                    paragraphs,
                    visual: HashMap::new(),
                })
            }
        };
        let visible = if self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.same(&cached.document))
        {
            cached
                .visual
                .retain(|index, _| self.visible.contains(index));
            self.visible
                .clone()
                .filter_map(|index| {
                    let shape = self.shaped(index)?;
                    let replaces = cached.paragraphs.get(index)?.clone();
                    let runs = if let Some(visual) = cached.visual.get(&index)
                        && visual.layout.as_ptr() == Arc::as_ptr(&shape.layout)
                    {
                        visual.runs.clone()
                    } else {
                        let mut start = cached.runs.get(replaces.start)?.start;
                        let paragraph = cached.document.paragraph(index)?;
                        let newline = index + 1 < cached.document.paragraph_count();
                        let layout = VisualParagraph::new(shape, newline);
                        let mut runs = Vec::new();
                        append_paragraph(
                            &mut runs,
                            paragraph,
                            &mut start,
                            newline,
                            self.theme,
                            Some(&layout),
                        );
                        let runs: Arc<[_]> = runs.into();
                        cached.visual.insert(
                            index,
                            CachedVisual {
                                layout: Arc::downgrade(&shape.layout),
                                runs: runs.clone(),
                            },
                        );
                        runs
                    };
                    Some(SemanticTextLayout {
                        replaces,
                        runs,
                        offset_y: self.vertical_origin(index, shape),
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        SemanticText {
            revision,
            selection,
            runs: cached.runs.clone(),
            origin: [0.; 2],
            scale: 1.,
            custom_links: self.link_handler.is_some(),
            visible,
        }
    }
}

fn append_paragraph(
    runs: &mut Vec<SemanticTextRun>,
    paragraph: &Paragraph,
    start: &mut usize,
    newline: bool,
    theme: Theme,
    visual: Option<&VisualParagraph>,
) {
    let mut value: String = paragraph.runs.iter().map(|run| run.text.as_str()).collect();
    if newline {
        value.push('\n');
    }
    let fallback = Attributes::default();
    let objects = InlineObjects::new(paragraph, *start);
    let mut style_runs = paragraph.runs.iter();
    let mut current = style_runs.next();
    let mut end = current.map_or(0, |run| run.text.len());
    let mut words = value.unicode_word_indices().map(|(at, _)| at).peekable();
    let from = runs.len();
    let mut style = None;
    let mut previous_line = 0;
    let mut direction = None;
    let mut geometry = Vec::new();
    for (byte, grapheme) in value.grapheme_indices(true) {
        while current.is_some() && byte >= end {
            current = style_runs.next();
            end += current.map_or(0, |run| run.text.len());
        }
        let attrs = current.map_or(&fallback, |run| &run.attributes);
        let link = objects.link_at(byte);
        let attachment = objects.attachments.get(&byte);
        let line = visual.map_or(0, |layout| layout.line_at(byte));
        let rect = visual
            .and_then(|layout| layout.characters.get(&byte).copied())
            .filter(|_| grapheme.len() <= usize::from(u8::MAX));
        let rtl = rect.map(|rect| rect.right_to_left);
        if style != Some(attrs)
            || line != previous_line
            || direction != rtl
            || runs
                .last()
                .is_some_and(|run| run.attachment.as_ref() != attachment)
            || runs
                .last()
                .is_some_and(|run| run.character_lengths.len() >= 255)
        {
            if runs.len() > from {
                let previous = runs.last_mut().unwrap();
                previous.ends_line = line != previous_line;
                previous.geometry = geometry_for_run(&geometry);
                geometry.clear();
            }
            let mut run = styled_run(*start, attrs, &paragraph.style, theme);
            run.link = link.cloned();
            run.attachment = attachment.cloned();
            runs.push(run);
            style = Some(attrs);
            previous_line = line;
            direction = rtl;
        }
        let run = runs.last_mut().expect("nonempty fragment for a grapheme");
        while words.peek().is_some_and(|&word| word < byte) {
            words.next();
        }
        if words.next_if_eq(&byte).is_some() {
            run.word_starts.push(run.character_lengths.len() as u8);
        }
        *start += grapheme.chars().count();
        run.value.push_str(grapheme);
        if let Ok(length) = u8::try_from(grapheme.len()) {
            run.character_lengths.push(length);
            geometry.extend(rect);
        } else {
            // AccessKit stores byte lengths in u8. A pathological combining
            // sequence still has to round-trip without losing any code point.
            run.character_lengths
                .extend(grapheme.chars().map(|ch| ch.len_utf8() as u8));
        }
    }
    if from == runs.len() {
        runs.push(styled_run(*start, &fallback, &paragraph.style, theme));
    }
    let last = runs.last_mut().unwrap();
    last.ends_line = true;
    last.geometry = geometry_for_run(&geometry);
}

fn styled_run(
    start: usize,
    attrs: &Attributes,
    paragraph: &ParagraphStyle,
    theme: Theme,
) -> SemanticTextRun {
    let font = f32::from(theme.metrics.font_size);
    let family = if attrs.code || attrs.font.is_empty() && paragraph.code_block {
        "monospace"
    } else if attrs.font.is_empty() {
        DEFAULT_UI_FONT_FAMILY
    } else {
        &attrs.font
    };
    let font_size = if attrs.size > 0. {
        attrs.size
    } else if attrs.code || paragraph.code_block {
        font * 0.92
    } else {
        super::layout::paragraph_font_size(font, paragraph.heading)
    };
    let foreground = if let Some(color) = attrs.color {
        theme.resolve(color)
    } else if !attrs.link.is_empty() {
        theme.accent
    } else if paragraph.quote || paragraph.checked {
        theme.muted
    } else {
        theme.foreground
    };
    SemanticTextRun {
        start,
        value: String::new(),
        character_lengths: Vec::new(),
        word_starts: Vec::new(),
        font_family: family.to_owned(),
        font_size,
        font_weight: if attrs.weight > 0 {
            attrs.weight
        } else if paragraph.heading > 0 {
            700
        } else {
            400
        },
        italic: attrs.italic,
        underline: attrs.underline || !attrs.link.is_empty(),
        strikethrough: attrs.strikethrough || paragraph.checked,
        foreground: rgba(foreground),
        background: attrs.background.map(|color| rgba(theme.resolve(color))),
        ends_line: false,
        geometry: None,
        link: None,
        attachment: None,
    }
}

#[derive(Clone, Copy)]
struct CharacterRect {
    bounds: [f32; 4],
    right_to_left: bool,
}

struct VisualParagraph {
    line_ends: Vec<usize>,
    characters: HashMap<usize, CharacterRect>,
}

impl VisualParagraph {
    fn new(shaped: &Shaped, newline: bool) -> Self {
        let mut result = Self {
            line_ends: Vec::new(),
            characters: HashMap::new(),
        };
        for line in shaped.layout.lines() {
            result.line_ends.push(line.text_range().end);
            let y0 = line.metrics().block_min_coord;
            let y1 = line.metrics().block_max_coord;
            for run in line.runs() {
                let mut clusters = run.visual_clusters();
                let Some(first) = clusters.next() else {
                    continue;
                };
                // Resolve the visual start once for the run. Parley accounts
                // for bidi reordering, alignment, and preceding inline boxes.
                let Some(offset) = first.visual_offset() else {
                    continue;
                };
                let mut x = shaped.left + offset;
                for cluster in std::iter::once(first).chain(clusters) {
                    let right = x + cluster.advance();
                    result.characters.insert(
                        cluster.text_range().start,
                        CharacterRect {
                            bounds: [x, y0, right, y1],
                            right_to_left: run.is_rtl(),
                        },
                    );
                    x = right;
                }
            }
        }
        for object in &shaped.positioned_attachments {
            let byte = shaped.attachment_offsets[object.id as usize];
            let x = shaped.left + object.x;
            let y = object.y;
            result.characters.insert(
                byte,
                CharacterRect {
                    bounds: [x, y, x + object.width, y + object.height],
                    right_to_left: false,
                },
            );
        }
        if newline {
            let caret = parley::Cursor::from_byte_index(
                &shaped.layout,
                shaped.text_len(),
                parley::Affinity::Upstream,
            )
            .geometry(&shaped.layout, 0.);
            let rtl = result
                .characters
                .iter()
                .max_by_key(|(byte, _)| *byte)
                .is_some_and(|(_, rect)| rect.right_to_left);
            let x = shaped.left + caret.x0 as f32;
            result.characters.insert(
                shaped.text_len(),
                CharacterRect {
                    bounds: [x, caret.y0 as f32, x, caret.y1 as f32],
                    right_to_left: rtl,
                },
            );
        }
        result
    }

    fn line_at(&self, byte: usize) -> usize {
        self.line_ends
            .partition_point(|&end| end <= byte)
            .min(self.line_ends.len().saturating_sub(1))
    }
}

fn geometry_for_run(chars: &[CharacterRect]) -> Option<SemanticTextGeometry> {
    SemanticTextGeometry::from_rects(
        chars.iter().map(|rect| rect.bounds),
        chars.first()?.right_to_left,
    )
}

#[derive(Default)]
struct InlineObjects {
    links: Vec<(Range<usize>, Arc<SemanticTextLink>)>,
    attachments: HashMap<usize, Arc<SemanticTextAttachment>>,
}

impl InlineObjects {
    fn new(paragraph: &Paragraph, mut start: usize) -> Self {
        let mut links: Vec<(Range<usize>, SemanticTextLink)> = Vec::new();
        let mut attachments = HashMap::new();
        let mut byte = 0;
        for run in &paragraph.runs {
            let end = byte + run.text.len();
            let attrs = &run.attributes;
            let label = if let Some(attachment) = &attrs.attachment {
                let label = if attachment.name.trim().is_empty() {
                    "Attachment"
                } else {
                    &attachment.name
                };
                attachments.insert(
                    byte,
                    Arc::new(SemanticTextAttachment {
                        start,
                        label: label.into(),
                    }),
                );
                label
            } else {
                run.text.as_str()
            };
            if !attrs.link.is_empty() {
                if let Some((range, link)) = links.last_mut()
                    && range.end == byte
                    && link.url == attrs.link
                {
                    range.end = end;
                    link.label.push_str(label);
                } else {
                    links.push((
                        byte..end,
                        SemanticTextLink {
                            start,
                            url: attrs.link.clone(),
                            label: label.into(),
                        },
                    ));
                }
            }
            byte = end;
            start += run.text.chars().count();
        }
        Self {
            links: links
                .into_iter()
                .map(|(range, link)| (range, Arc::new(link)))
                .collect(),
            attachments,
        }
    }

    fn link_at(&self, byte: usize) -> Option<&Arc<SemanticTextLink>> {
        let index = self.links.partition_point(|(range, _)| range.end <= byte);
        let (range, link) = self.links.get(index)?;
        range.contains(&byte).then_some(link)
    }
}

impl RichTextEditor {
    pub(super) fn accessible_link_url(&self, revision: u64, start: usize) -> Option<String> {
        let (text, current, _) = self.document.accessibility_snapshot();
        if current != revision || start >= text.len() {
            return None;
        }
        let (_, offset, paragraph) = text.locate(start);
        InlineObjects::new(paragraph, offset)
            .links
            .into_iter()
            .find(|(_, link)| link.start == start)
            .map(|(_, link)| link.url.clone())
    }
}
