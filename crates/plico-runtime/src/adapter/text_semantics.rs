use super::*;
use kurbo::{Affine, Rect};
use plico::TextInputCharacterRect;
use plico_renderer::platform::accessibility::{
    SemanticText, SemanticTextGeometry, SemanticTextLayout, SemanticTextRun,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use unicode_segmentation::UnicodeSegmentation;

pub(super) struct InputDocument {
    pub(super) version: InputDocumentVersion,
    text: SemanticText,
    layout: Option<DocumentLayout>,
}

#[derive(PartialEq)]
#[allow(
    clippy::large_enum_variant,
    reason = "Compare the geometry key inline on each snapshot without allocating on a cache hit."
)]
enum DocumentLayout {
    Buffer(crate::input::AccessibleLayoutKey),
    Client {
        rectangles: Arc<[TextInputCharacterRect]>,
        transform: Affine,
    },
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
        client_geometry: Option<Arc<[TextInputCharacterRect]>>,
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
                layout: None,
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
        let runs_changed = content_changed
            || document.text.runs.first().is_none_or(|run| {
                run.font_family != template.font_family
                    || run.font_size != template.font_size
                    || run.font_weight != template.font_weight
                    || run.foreground != template.foreground
                    || run.italic != template.italic
            });
        if runs_changed {
            document.text.runs = plain_runs(value, template.clone()).into();
        }
        document.text.selection = selection;
        let input = self.input_layouts.get(&entity);
        let layout = match version {
            InputDocumentVersion::Buffer(revision) => input
                .and_then(|input| input.accessible_layout_key(revision, placed))
                .map(DocumentLayout::Buffer),
            InputDocumentVersion::Client { .. } => client_geometry.map(|rectangles| {
                let [left, top, ..] = placed.rect.map(f64::from);
                DocumentLayout::Client {
                    rectangles,
                    transform: placed.world_transform * Affine::translate((left, top)),
                }
            }),
        };
        if runs_changed || document.layout != layout {
            document.text.visible = if let Some(layout) = &layout {
                let characters = match layout {
                    DocumentLayout::Buffer(key) => {
                        let mut characters = BTreeMap::new();
                        input
                            .expect("the buffer layout came from this input")
                            .visit_accessible_characters(value, key, |byte, line, bounds, rtl| {
                                let line = line.to_bits() as usize;
                                characters.insert(byte, Character { line, bounds, rtl });
                            });
                        characters
                    }
                    DocumentLayout::Client {
                        rectangles,
                        transform,
                    } => client_characters(value, rectangles, *transform),
                };
                visible_runs(&document.text.runs, &template, &characters)
            } else {
                Vec::new()
            };
            document.layout = layout;
        }
        document.text.clone()
    }
}

struct Character {
    line: usize,
    bounds: [f32; 4],
    rtl: bool,
}

fn client_characters(
    value: &str,
    rectangles: &[TextInputCharacterRect],
    transform: Affine,
) -> BTreeMap<usize, Character> {
    let positions: BTreeMap<_, _> = rectangles.iter().map(|rect| (rect.offset, rect)).collect();
    let Some((&last, _)) = positions.last_key_value() else {
        return BTreeMap::new();
    };
    let mirrored = transform.as_coeffs()[0] < 0.;
    let mut offset = 0;
    let mut characters = BTreeMap::new();
    for (byte, grapheme) in value.grapheme_indices(true) {
        if offset > last {
            break;
        }
        if let Some(rect) = positions.get(&offset) {
            let [left, top, right, bottom] = rect.bounds;
            if rect.bounds.iter().all(|coordinate| coordinate.is_finite())
                && right >= left
                && bottom > top
            {
                let bounds = transform.transform_rect_bbox(Rect::new(left, top, right, bottom));
                let bounds = [bounds.x0, bounds.y0, bounds.x1, bounds.y1].map(|axis| axis as f32);
                if bounds.iter().all(|axis| axis.is_finite()) {
                    characters.insert(
                        byte,
                        Character {
                            line: rect.line,
                            bounds,
                            rtl: rect.right_to_left ^ mirrored,
                        },
                    );
                }
            }
        }
        offset += grapheme.encode_utf16().count();
    }
    characters
}

fn visible_runs(
    logical: &[SemanticTextRun],
    template: &SemanticTextRun,
    characters: &BTreeMap<usize, Character>,
) -> Vec<SemanticTextLayout> {
    let mut byte = 0;
    let mut visible = Vec::new();
    for (index, run) in logical.iter().enumerate() {
        let end = byte + run.value.len();
        if characters.range(byte..end).next().is_some() {
            visible.push(SemanticTextLayout {
                replaces: index..index + 1,
                runs: position_run(run, template, characters, byte).into(),
                offset_y: 0.,
            });
        }
        byte = end;
    }
    visible
}

fn position_run(
    logical: &SemanticTextRun,
    template: &SemanticTextRun,
    characters: &BTreeMap<usize, Character>,
    origin: usize,
) -> Vec<SemanticTextRun> {
    let mut output = Vec::new();
    let mut run = SemanticTextRun {
        start: logical.start,
        ..template.clone()
    };
    let mut rectangles = Vec::new();
    let mut span = None::<(usize, bool)>;
    let mut byte = 0;
    let mut scalar = logical.start;
    let mut words = logical.word_starts.iter().copied().peekable();
    for (index, &length) in logical.character_lengths.iter().enumerate() {
        let position = characters.get(&(origin + byte));
        let key = position.map(|character| (character.line, character.rtl));
        if key != span && !run.character_lengths.is_empty() {
            run.ends_line = span.zip(key).is_some_and(|(old, new)| old.0 != new.0);
            run.geometry = SemanticTextGeometry::from_rects(
                rectangles.iter().copied(),
                span.is_some_and(|(_, rtl)| rtl),
            );
            output.push(run);
            run = SemanticTextRun {
                start: scalar,
                ..template.clone()
            };
            rectangles.clear();
        }
        span = key;
        if let Some(character) = position {
            rectangles.push(character.bounds);
        }
        if words.next_if_eq(&(index as u8)).is_some() {
            run.word_starts.push(run.character_lengths.len() as u8);
        }
        let end = byte + usize::from(length);
        let value = &logical.value[byte..end];
        run.value.push_str(value);
        run.character_lengths.push(length);
        scalar += value.chars().count();
        byte = end;
    }
    run.ends_line = logical.ends_line
        || span
            .zip(characters.get(&(origin + byte)))
            .is_some_and(|((line, _), next)| line != next.line);
    run.geometry = SemanticTextGeometry::from_rects(
        rectangles.iter().copied(),
        span.is_some_and(|(_, rtl)| rtl),
    );
    output.push(run);
    output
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
