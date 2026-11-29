use super::*;
use plico_renderer::platform::accessibility::{SemanticText, SemanticTextRun};
use std::sync::atomic::{AtomicU64, Ordering};
use unicode_segmentation::UnicodeSegmentation;

pub(super) struct InputDocument {
    pub(super) version: InputDocumentVersion,
    text: SemanticText,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum InputDocumentVersion {
    Buffer(u64),
    Client { binding: u64, revision: u64 },
}

impl Adapter {
    pub(super) fn input_text_document(
        &self,
        entity: Entity,
        version: InputDocumentVersion,
        value: &str,
        selection: [usize; 2],
        placed: &plico_renderer::layout::PlacedNode,
    ) -> SemanticText {
        let mut semantic = self.semantic.borrow_mut();
        let style = &placed.paint;
        let rgba = style.text_color.to_rgba8();
        let template = SemanticTextRun {
            font_family: style
                .font_family
                .as_deref()
                .unwrap_or(&self.font_family)
                .to_owned(),
            font_size: style.font_size,
            font_weight: style.font_weight as u16,
            italic: style.font_italic,
            foreground: [rgba.r, rgba.g, rgba.b, rgba.a],
            ..Default::default()
        };
        let document = semantic
            .input_text
            .entry(entity)
            .or_insert_with(|| InputDocument {
                version,
                text: SemanticText {
                    revision: 0,
                    selection: [0, 0],
                    runs: Arc::new([]),
                    origin: [0., 0.],
                    scale: 1.,
                    custom_links: false,
                    visible: Vec::new(),
                },
            });
        let content_changed = document.version != version || document.text.revision == 0;
        if content_changed {
            static NEXT: AtomicU64 = AtomicU64::new(1);
            document.version = version;
            document.text.revision =
                SemanticText::INPUT_REVISION | NEXT.fetch_add(1, Ordering::Relaxed);
        }
        if content_changed
            || document.text.runs.first().is_none_or(|run| {
                run.font_family != template.font_family
                    || run.font_size != template.font_size
                    || run.font_weight != template.font_weight
                    || run.foreground != template.foreground
                    || run.italic != template.italic
            })
        {
            document.text.runs = plain_runs(value, template).into();
        }
        document.text.selection = selection;
        document.text.origin = placed.content_origin;
        document.text.clone()
    }
}

pub(super) fn utf16_to_scalar(text: &str, offset: usize) -> usize {
    let mut units = 0;
    text.chars()
        .take_while(|ch| {
            units += ch.len_utf16();
            units <= offset
        })
        .count()
}

// AccessKit stores character lengths and word starts in one byte. Start a
// new run at that limit or at a line break while preserving scalar offsets.
fn plain_runs(value: &str, template: SemanticTextRun) -> Vec<SemanticTextRun> {
    let mut runs = Vec::new();
    let mut run = template.clone();
    let mut start = 0;
    let mut words = value
        .unicode_word_indices()
        .map(|(byte, _)| byte)
        .peekable();
    for (byte, grapheme) in value.grapheme_indices(true) {
        if run.character_lengths.len() >= 255 || run.ends_line {
            runs.push(run);
            run = SemanticTextRun {
                start,
                ..template.clone()
            };
        }
        while words.peek().is_some_and(|&word| word < byte) {
            words.next();
        }
        if words.next_if_eq(&byte).is_some() {
            run.word_starts.push(run.character_lengths.len() as u8);
        }
        if let Ok(length) = u8::try_from(grapheme.len()) {
            run.character_lengths.push(length);
        } else {
            run.character_lengths
                .extend(grapheme.chars().map(|ch| ch.len_utf8() as u8));
        }
        run.value.push_str(grapheme);
        start += grapheme.chars().count();
        run.ends_line = matches!(
            grapheme,
            "\n" | "\r\n" | "\r" | "\u{0085}" | "\u{2028}" | "\u{2029}"
        );
    }
    if run.ends_line {
        runs.push(run);
        run = SemanticTextRun { start, ..template };
    }
    run.ends_line = true;
    runs.push(run);
    runs
}
