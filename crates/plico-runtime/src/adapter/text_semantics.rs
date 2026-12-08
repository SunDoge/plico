use super::*;
use kurbo::{Affine, Rect};
use plico::TextInputCharacterRect;
use plico_renderer::platform::accessibility::{
    SemanticText, SemanticTextRun, TextCharacterGeometry, plain_text_runs, positioned_text_runs,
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
            document.text.runs = plain_text_runs(value, template.clone()).into();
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
                                characters
                                    .insert(byte, TextCharacterGeometry { line, bounds, rtl });
                            });
                        characters
                    }
                    DocumentLayout::Client {
                        rectangles,
                        transform,
                    } => client_characters(value, rectangles, *transform),
                };
                positioned_text_runs(&document.text.runs, &template, &characters)
            } else {
                Vec::new()
            };
            document.layout = layout;
        }
        document.text.clone()
    }
}

fn client_characters(
    value: &str,
    rectangles: &[TextInputCharacterRect],
    transform: Affine,
) -> BTreeMap<usize, TextCharacterGeometry> {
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
                        TextCharacterGeometry {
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
