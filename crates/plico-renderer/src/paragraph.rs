//! Bridge native and portable layouts to the retained scene.
mod visual;
use crate::style::Paint;
pub use plico_text::{
    NativeParagraph, ParagraphEngine, ParagraphError, ParagraphGeometry, ParagraphMetrics,
    ParagraphRequest,
};
use std::{rc::Rc, sync::Arc};
pub use visual::{VisualCaret, VisualCarets, move_visual_selection};

/// Build a request for a resolved text node.
pub fn request_from_paint(paint: &Paint, width: Option<f32>) -> Option<ParagraphRequest> {
    Some(ParagraphRequest {
        font_revision: 0,
        raster_scale_hint: None,
        raster_unhinted: false,
        text: paint.text.clone()?,
        font_size: paint.font_size,
        font_weight: paint.font_weight,
        italic: paint.font_italic,
        tabular_nums: paint.flags.contains(crate::style::PaintFlags::TABULAR_NUMS),
        letter_spacing: paint.letter_spacing,
        line_height: paint.line_height,
        align: paint.text_align,
        color: crate::text::brush_for_color(paint.text_color),
        runs: paint.text_runs.clone(),
        family: paint
            .font_family
            .clone()
            .unwrap_or_else(|| crate::text::DEFAULT_UI_FONT_FAMILY.into()),
        width,
        wrap: paint.wrap_text || paint.text_max_lines > 0,
        max_lines: paint.text_max_lines as usize,
        ellipsis: paint.text_ellipsis || (paint.text_max_lines > 0 && !paint.text_clip_lines),
    })
}
/// Ordinary paragraph geometry used by selection and control alignment.
#[derive(Clone)]
pub enum ParagraphLayout {
    /// Default renderer-neutral text path.
    Parley(Arc<parley::Layout<[u8; 4]>>),
    /// Host-native paragraph path.
    Native(Rc<dyn NativeParagraph>),
}
impl ParagraphLayout {
    /// Visit shaped character geometry on visible lines, in paragraph coordinates.
    /// The byte offsets are in the original text, before bidirectional reordering.
    pub fn visit_visible_characters(
        &self,
        text: &str,
        vertical: std::ops::Range<f32>,
        mut visit: impl FnMut(usize, [f32; 4], bool),
    ) {
        let visible = |top, bottom| top < vertical.end && bottom > vertical.start;
        match self {
            Self::Parley(layout) => {
                for line in layout.lines().filter(|line| {
                    let metrics = line.metrics();
                    visible(metrics.block_min_coord, metrics.block_max_coord)
                }) {
                    let metrics = line.metrics();
                    for run in line.runs() {
                        let mut clusters = run.visual_clusters();
                        let Some(first) = clusters.next() else {
                            continue;
                        };
                        let Some(mut x) = first.visual_offset() else {
                            continue;
                        };
                        for cluster in std::iter::once(first).chain(clusters) {
                            let right = x + cluster.advance();
                            visit(
                                cluster.text_range().start,
                                [x, metrics.block_min_coord, right, metrics.block_max_coord],
                                run.is_rtl(),
                            );
                            x = right;
                        }
                    }
                }
            }
            Self::Native(native) => {
                use unicode_segmentation::UnicodeSegmentation;
                let start = native
                    .line_range_at(vertical.start)
                    .map_or(0, |line| line.start);
                let end = native
                    .line_range_at(vertical.end)
                    .map_or(text.len(), |line| line.end);
                let Some(lines) = text.get(start..end) else {
                    return;
                };
                for (offset, grapheme) in lines.grapheme_indices(true) {
                    let byte = start + offset;
                    let end = byte + grapheme.len();
                    let bounds = native
                        .selection_rects(byte..end)
                        .into_iter()
                        .next()
                        .or_else(|| {
                            native
                                .caret_rect(byte)
                                .map(|[x, top, _, bottom]| [x, top, x, bottom])
                        });
                    let Some([left, top, right, bottom]) = bounds else {
                        continue;
                    };
                    if visible(top, bottom) {
                        let y = (top + bottom) * 0.5;
                        let width = right - left;
                        let rtl = native.hit_test(left + width * 0.125, y)
                            > native.hit_test(right - width * 0.125, y);
                        visit(byte, [left, top, right, bottom], rtl);
                    }
                }
            }
        }
    }

    /// Content metrics, including intrinsic widths when the backend provides them.
    pub fn metrics(&self) -> ParagraphMetrics {
        match self {
            Self::Native(paragraph) => paragraph.metrics(),
            Self::Parley(_) => self.geometry().with_intrinsic_widths([0.; 2]),
        }
    }

    /// Dimensions of the current layout in logical pixels.
    pub fn size(&self) -> [f32; 2] {
        match self {
            Self::Native(paragraph) => paragraph.geometry().size,
            Self::Parley(paragraph) => [paragraph.width(), paragraph.height()],
        }
    }

    /// Geometry of the current layout without requesting intrinsic widths.
    pub fn geometry(&self) -> ParagraphGeometry {
        match self {
            Self::Native(paragraph) => paragraph.geometry(),
            Self::Parley(paragraph) => {
                let mut lines = paragraph.lines();
                let first = lines
                    .next()
                    .map(|line| (line.metrics().baseline, line.metrics().line_height));
                let last = lines
                    .last()
                    .map(|line| line.metrics().baseline)
                    .or(first.map(|line| line.0));
                ParagraphGeometry {
                    size: [paragraph.width(), paragraph.height()],
                    baselines: [first.map(|line| line.0), last],
                    first_line_height: first.map_or(0., |line| line.1),
                }
            }
        }
    }

    /// UTF-8 insertion boundary nearest a local point.
    pub fn hit_test(&self, x: f32, y: f32) -> usize {
        match self {
            Self::Native(p) => p.hit_test(x, y),
            Self::Parley(p) => parley::Cursor::from_point(p, x, y).index(),
        }
    }
    /// Visual line under a local y coordinate, independent of bidi direction.
    pub fn line_range_at(&self, y: f32) -> Option<std::ops::Range<usize>> {
        if !y.is_finite() {
            return None;
        }
        match self {
            Self::Native(p) => p.line_range_at(y),
            Self::Parley(p) => p
                .lines()
                .find(|line| y < line.metrics().block_max_coord)
                .or_else(|| p.lines().next_back())
                .map(|line| line.text_range()),
        }
    }
    /// Caret bounds from the selected provider, in logical coordinates.
    pub fn caret_rect(&self, byte: usize) -> Option<[f32; 4]> {
        match self {
            Self::Native(p) => p.caret_rect(byte),
            Self::Parley(p) => {
                let r = parley::Cursor::from_byte_index(p, byte, parley::Affinity::Downstream)
                    .geometry(p, 1.);
                Some([r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32])
            }
        }
    }
    /// Selection rectangles in paragraph coordinates.
    pub fn selection_rects(&self, range: std::ops::Range<usize>) -> Vec<[f32; 4]> {
        match self {
            Self::Native(p) => p.selection_rects(range),
            Self::Parley(p) => parley::Selection::new(
                parley::Cursor::from_byte_index(p, range.start, parley::Affinity::Downstream),
                parley::Cursor::from_byte_index(p, range.end, parley::Affinity::Upstream),
            )
            .geometry(p)
            .into_iter()
            .map(|(r, _)| [r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32])
            .collect(),
        }
    }
}
