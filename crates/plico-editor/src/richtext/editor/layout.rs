// Native paragraph layout following MyGO ui/richtext/view.go and heights.go.
use super::super::{Attachment, ListKind, Paragraph, ParagraphStyle, Text};
use parley::{
    Affinity, Alignment, AlignmentOptions, Cursor, FontFamily, FontStyle, FontWeight, InlineBox,
    InlineBoxKind, Layout, StyleProperty, VerticalAlign,
};
use plico::{Align, Theme};
use plico_renderer::{TextContext, text::DEFAULT_UI_FONT_FAMILY};
use std::{ops::Range, sync::Arc};

const HEADING_SCALE: [f32; 6] = [1.8, 1.45, 1.2, 1.1, 1., 0.9];

fn heading_scale(heading: u8) -> Option<f32> {
    heading
        .checked_sub(1)
        .and_then(|index| HEADING_SCALE.get(index as usize))
        .copied()
}

pub(super) fn paragraph_font_size(font: f32, heading: u8) -> f32 {
    font * heading_scale(heading).unwrap_or(1.)
}

pub(super) type TextLayout = Layout<[u8; 4]>;

pub(super) struct Shaped {
    pub text: String,
    pub layout: Arc<TextLayout>,
    pub left: f32,
    pub above: f32,
    pub height: f32,
    pub backgrounds: Vec<(Range<usize>, u32, bool)>,
    pub attachments: Vec<Attachment>,
    pub attachment_offsets: Vec<usize>,
    pub links: Vec<(Range<usize>, String)>,
}

impl Shaped {
    pub fn cursor(&self, rune: usize, affinity: Affinity) -> Cursor {
        Cursor::from_byte_index(&self.layout, byte_at(&self.text, rune), affinity)
    }

    pub fn rune_at(&self, byte: usize) -> usize {
        self.text[..byte.min(self.text.len())].chars().count()
    }
}

pub(super) fn padding(theme: Theme) -> [f32; 2] {
    let spacing = f32::from(theme.metrics.spacing);
    [3. * spacing, 2.5 * spacing]
}

fn depth(style: &ParagraphStyle) -> f32 {
    if style.quote {
        f32::from(style.quote_depth.max(1))
    } else {
        0.
    }
}

pub(super) fn quote_bar_x(style: &ParagraphStyle, font: f32, bar: u8) -> f32 {
    f32::from(style.indent) * font * 1.7 + f32::from(bar) * font * 1.7 * 0.75
}

pub(super) fn shape(
    tcx: &mut TextContext,
    document: &Text,
    index: usize,
    width: f32,
    theme: Theme,
) -> Shaped {
    let paragraph = document.paragraph(index).unwrap();
    let style = &paragraph.style;
    let font = f32::from(theme.metrics.font_size);
    let [pad, _] = padding(theme);
    let indent = font * 1.7;
    let code_pad = if style.code_block { font * 0.7 } else { 0. };
    let left = pad
        + indent
            * (f32::from(style.indent)
                + f32::from(style.list != ListKind::None)
                + 0.75 * depth(style))
        + code_pad;
    let available = (width - left - pad - code_pad).max(1.);
    let heading_scale = heading_scale(style.heading);
    let font_size = if style.code_block {
        font * 0.92
    } else {
        paragraph_font_size(font, style.heading)
    };
    let [above, below] = if let Some(scale) = heading_scale {
        [
            if index == 0 { 0. } else { font * scale * 0.6 },
            font * scale * 0.25,
        ]
    } else if style.code_block {
        [
            if index
                .checked_sub(1)
                .and_then(|i| document.paragraph(i))
                .is_some_and(|p| p.style.code_block)
            {
                0.
            } else {
                font * 0.5
            },
            if document
                .paragraph(index + 1)
                .is_some_and(|p| p.style.code_block)
            {
                0.
            } else {
                font * 0.5
            },
        ]
    } else {
        [0., 0.]
    };
    let text = projected_text(paragraph);
    let mut builder = tcx
        .layout_cx
        .ranged_builder(&mut tcx.font_cx, &text, 1., false);
    builder.push_default(StyleProperty::FontFamily(FontFamily::from(
        if style.code_block {
            "monospace"
        } else {
            DEFAULT_UI_FONT_FAMILY
        },
    )));
    builder.push_default(StyleProperty::FontSize(font_size));
    builder.push_default(StyleProperty::FontWeight(FontWeight::new(
        if style.heading > 0 { 700. } else { 400. },
    )));
    let foreground = if style.quote || style.checked {
        theme.muted
    } else {
        theme.foreground
    };
    builder.push_default(StyleProperty::Brush(rgba(foreground)));
    let mut backgrounds = Vec::new();
    let mut attachments = Vec::new();
    let mut attachment_offsets = Vec::new();
    let mut links = Vec::new();
    let mut start = 0;
    for run in &paragraph.runs {
        let attributes = &run.attributes;
        let end = start + run.text.len();
        let range = start..end;
        if !attributes.link.is_empty() {
            links.push((range.clone(), attributes.link.clone()));
        }
        if attributes.code || !attributes.font.is_empty() {
            let family = if attributes.code {
                "monospace"
            } else {
                &attributes.font
            };
            builder.push(
                StyleProperty::FontFamily(FontFamily::from(family)),
                range.clone(),
            );
        }
        if attributes.size > 0. || attributes.code {
            let size = if attributes.size > 0. {
                attributes.size
            } else {
                font * 0.92
            };
            builder.push(StyleProperty::FontSize(size), range.clone());
        }
        if attributes.weight > 0 {
            builder.push(
                StyleProperty::FontWeight(FontWeight::new(f32::from(attributes.weight))),
                range.clone(),
            );
        }
        if attributes.italic {
            builder.push(StyleProperty::FontStyle(FontStyle::Italic), range.clone());
        }
        if attributes.underline || !attributes.link.is_empty() {
            builder.push(StyleProperty::Underline(true), range.clone());
        }
        if attributes.strikethrough || style.checked {
            builder.push(StyleProperty::Strikethrough(true), range.clone());
        }
        if let Some(color) = attributes.color {
            builder.push(
                StyleProperty::Brush(rgba(theme.resolve(color))),
                range.clone(),
            );
        } else if !attributes.link.is_empty() {
            builder.push(StyleProperty::Brush(rgba(theme.accent)), range.clone());
        }
        if let Some(color) = attributes.background {
            backgrounds.push((range, theme.resolve(color), false));
        } else if attributes.code {
            backgrounds.push((range, theme.foreground, true));
        }
        if let Some(attachment) = &attributes.attachment {
            let natural_width = if attachment.width > 0. {
                attachment.width
            } else {
                font * 5.
            };
            let natural_height = if attachment.height > 0. {
                attachment.height
            } else {
                font * 1.4
            };
            let width = natural_width.min(available);
            builder.push_inline_box(InlineBox {
                id: attachments.len() as u64,
                kind: InlineBoxKind::InFlow,
                index: start,
                width,
                height: natural_height * (width / natural_width),
                baseline: None,
                vertical_align: VerticalAlign::BASELINE,
            });
            attachments.push(attachment.clone());
            attachment_offsets.push(start);
        }
        start = end;
    }
    let mut layout = builder.build(&text);
    layout.break_all_lines(Some(available));
    let alignment = match style.align {
        Align::Center => Alignment::Center,
        Align::End => Alignment::End,
        _ => Alignment::Start,
    };
    layout.align(alignment, AlignmentOptions::default());
    let height = above + layout.height().max(font_size) + below;
    Shaped {
        text,
        layout: Arc::new(layout),
        left,
        above,
        height,
        backgrounds,
        attachments,
        attachment_offsets,
        links,
    }
}

fn projected_text(paragraph: &Paragraph) -> String {
    let mut text = String::new();
    for run in &paragraph.runs {
        if run.attributes.attachment.is_some() {
            // Keep the replacement object's UTF-8 length and rune index.
            // The inline box supplies its advance, not the placeholder glyph.
            text.push('\u{200b}');
        } else {
            text.push_str(&run.text);
        }
    }
    text
}

pub(super) fn byte_at(text: &str, rune: usize) -> usize {
    text.char_indices()
        .nth(rune)
        .map_or(text.len(), |(byte, _)| byte)
}

pub(super) fn rgba(color: u32) -> [u8; 4] {
    let [_, r, g, b] = color.to_be_bytes();
    [r, g, b, 255]
}
