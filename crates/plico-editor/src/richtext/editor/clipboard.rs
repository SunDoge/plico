#[path = "clipboard_images.rs"]
mod images;
use super::{RichTextEditor, Text};
use crate::richtext::{Attachment, Attributes, OBJECT_REPLACEMENT, Paragraph, Run};
use plico_renderer::{
    WidgetRasterImage,
    platform::{ClipboardContent, EffectCompletion, EffectId, EffectPayload, EffectResult},
};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering},
};

static IMAGE_ID: AtomicU64 = AtomicU64::new(0);
const RICH_TEXT: &str = "application/x-plico-rich-text";
const RTF: &str = "text/rtf";
const MARKDOWN: &str = "text/markdown";

fn pasted_rich_text(content: &ClipboardContent) -> Option<Text> {
    content
        .formats
        .get(RICH_TEXT)
        .and_then(|bytes| serde_json::from_slice::<Vec<Paragraph>>(bytes).ok())
        .map(|mut paragraphs| {
            images::restore(content, &mut paragraphs);
            for paragraph in &mut paragraphs {
                paragraph.style.id.clear();
                for attributes in paragraph
                    .runs
                    .iter_mut()
                    .map(|run| &mut run.attributes)
                    .chain(&mut paragraph.end_attributes)
                {
                    use crate::richtext::html::valid_url;
                    if valid_url(&attributes.link).is_none() {
                        attributes.link.clear();
                    }
                    if let Some(attachment) = &mut attributes.attachment
                        && valid_url(&attachment.url).is_none()
                    {
                        attachment.url.clear();
                    }
                }
            }
            Text::from_paragraphs(paragraphs)
        })
        .filter(|text| !text.is_empty())
        .or_else(|| {
            content
                .html
                .as_deref()
                .map(Text::from_html)
                .filter(|text| !text.is_empty())
        })
        .or_else(|| {
            content
                .formats
                .get(RTF)
                .map(|bytes| Text::from_rtf(bytes))
                .filter(|text| !text.is_empty())
        })
        .or_else(|| {
            content
                .formats
                .get(MARKDOWN)
                .and_then(|bytes| std::str::from_utf8(bytes).ok())
                .map(Text::from_markdown)
                .filter(|text| !text.is_empty())
        })
}

struct PendingPaste {
    id: EffectId,
    stamp: (u64, [usize; 2]),
    match_style: bool,
    from_menu: bool,
}

#[derive(Default)]
pub(super) struct Clipboard {
    pending: Option<PendingPaste>,
    changed: bool,
}

impl Clipboard {
    pub fn cancel_paste(&mut self) {
        self.pending = None;
    }

    pub fn cancel_focused_paste(&mut self) {
        if self
            .pending
            .as_ref()
            .is_some_and(|request| !request.from_menu)
        {
            self.cancel_paste();
        }
    }

    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }
}

impl RichTextEditor {
    pub(super) fn copy_rich(&mut self, text: &Text) {
        if !text.is_empty() {
            let mut formats = BTreeMap::from([(MARKDOWN.into(), text.to_markdown().into_bytes())]);
            let paragraphs: Vec<_> = text
                .paragraphs()
                .cloned()
                .map(|mut paragraph| {
                    paragraph.style.id.clear();
                    paragraph
                })
                .collect();
            if let Ok(bytes) = serde_json::to_vec(&paragraphs) {
                if let Some(token) = images::capture(&paragraphs, &self.images, &bytes) {
                    formats.insert(images::LOCAL_COPY.into(), token);
                }
                formats.insert(RICH_TEXT.into(), bytes);
            }
            self.effects
                .push(EffectPayload::ClipboardWriteContent(ClipboardContent {
                    html: Some(text.to_html(self.theme)),
                    text: Some(text.plain_text()),
                    formats,
                    ..ClipboardContent::default()
                }));
        }
    }

    pub(super) fn request_rich_paste(&mut self, match_style: bool, from_menu: bool) {
        let payload = if match_style {
            EffectPayload::ClipboardReadContent
        } else {
            EffectPayload::ClipboardReadFormats {
                formats: vec![
                    RICH_TEXT.into(),
                    RTF.into(),
                    MARKDOWN.into(),
                    images::LOCAL_COPY.into(),
                ],
            }
        };
        let id = self.effects.push(payload);
        self.clipboard.pending = Some(PendingPaste {
            id,
            stamp: self.document.position_stamp(),
            match_style,
            from_menu,
        });
    }

    pub(super) fn complete_clipboard(&mut self, completion: EffectCompletion) {
        if completion.op != EffectPayload::ClipboardReadContent.op()
            || self
                .clipboard
                .pending
                .as_ref()
                .is_none_or(|request| request.id != completion.id)
        {
            return;
        }
        let request = self.clipboard.pending.take().unwrap();
        let EffectResult::ClipboardContent(content) = completion.result else {
            return;
        };
        if self.read_only
            || (!self.focused && !request.from_menu)
            || self.document.position_stamp() != request.stamp
        {
            return;
        }
        let rich = (!request.match_style)
            .then(|| pasted_rich_text(&content))
            .flatten();
        let plain = content.text.filter(|text| !text.is_empty());
        let rich = rich.or_else(|| {
            if request.match_style || plain.is_some() {
                return None;
            }
            let raster = content.image?;
            let source =
                WidgetRasterImage::from_rgba8(raster.width, raster.height, raster.rgba).ok()?;
            let url = format!(
                "__plico_attachment/{}",
                IMAGE_ID.fetch_add(1, Ordering::Relaxed)
            );
            let attachment = Attachment {
                width: raster.width as f32,
                height: raster.height as f32,
                name: "Clipboard image".into(),
                url,
                image: Some(source.into()),
            };
            Some(Text::from_paragraphs([Paragraph {
                runs: vec![Run::new(
                    OBJECT_REPLACEMENT.to_string(),
                    Attributes {
                        attachment: Some(attachment),
                        ..Attributes::default()
                    },
                )],
                ..Paragraph::default()
            }]))
        });
        if self
            .document
            .paste_if_current(request.stamp, rich.as_ref(), plain)
        {
            self.reveal = true;
            self.clipboard.changed = true;
        }
    }
}
