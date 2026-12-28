use crate::FontAsset;
use std::{rc::Rc, sync::Arc};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
/// Resolved horizontal alignment for shaped text.
pub enum TextAlign {
    #[default]
    /// Start edge determined by writing direction.
    Start,
    /// Center each line in its available width.
    Center,
    /// End edge determined by writing direction.
    End,
    /// Expand inter-word spacing to fill each eligible line.
    Justify,
}

#[derive(Clone, Debug, PartialEq)]
/// Styled UTF-8 byte range layered over a text node's base style.
pub struct TextRun {
    /// UTF-8 byte range in the owning text string.
    pub range: std::ops::Range<usize>,
    /// Font size in logical pixels.
    pub font_size: f32,
    /// Numeric CSS font weight.
    pub font_weight: f32,
    /// Whether this range uses an italic face or synthetic skew.
    pub font_italic: bool,
    /// Line height and whether it is relative to font size.
    pub line_height: Option<(f32, bool)>,
    /// Draw the font's strikethrough decoration.
    pub strikethrough: bool,
    /// RGBA text brush.
    pub color: [u8; 4],
}

impl TextRun {
    /// A regular run using the paragraph's line height. Add overrides with struct update syntax.
    pub fn new(range: std::ops::Range<usize>, font_size: f32, color: [u8; 4]) -> Self {
        Self {
            range,
            font_size,
            color,
            font_weight: 400.,
            font_italic: false,
            line_height: None,
            strikethrough: false,
        }
    }
}

/// Backend-independent paragraph declaration, in logical pixels and UTF-8.
#[derive(Clone, Debug, PartialEq)]
pub struct ParagraphRequest {
    /// Host font-collection revision, so retained drawing detects font changes.
    pub font_revision: u64,
    /// Paint-only physical raster density for an active transform. Layout stays logical.
    pub raster_scale_hint: Option<f64>,
    /// Paint-only grid-fitting override for scaled text.
    pub raster_unhinted: bool,
    /// Original UTF-8 contents.
    pub text: Arc<str>,
    /// Base font size.
    pub font_size: f32,
    /// CSS font weight.
    pub font_weight: f32,
    /// Italic face selection.
    pub italic: bool,
    /// Enable OpenType tabular digits when supported by the font.
    pub tabular_nums: bool,
    /// Additional spacing in logical pixels.
    pub letter_spacing: f32,
    /// Line height and whether it is a font-size multiplier.
    pub line_height: Option<(f32, bool)>,
    /// Paragraph alignment.
    pub align: TextAlign,
    /// Base RGBA color.
    pub color: [u8; 4],
    /// Range overrides, indexed by UTF-8 bytes.
    pub runs: Arc<[TextRun]>,
    /// Comma-separated family preference list.
    pub family: Arc<str>,
    /// Wrapping/truncation width; absent means intrinsic width.
    pub width: Option<f32>,
    /// Whether wrapping is enabled.
    pub wrap: bool,
    /// Prefer grapheme boundaries over word boundaries when wrapping.
    pub break_all: bool,
    /// Zero means unlimited.
    pub max_lines: usize,
    /// Append an ellipsis to the final truncated line.
    pub ellipsis: bool,
}
impl ParagraphRequest {
    /// Unconstrained, regular-weight system text in logical pixels.
    /// Set a finite width to wrap the paragraph.
    pub fn new(text: impl Into<Arc<str>>, font_size: f32) -> Self {
        static SYSTEM: std::sync::LazyLock<Arc<str>> =
            std::sync::LazyLock::new(|| "system-ui".into());
        Self::with_family(text.into(), font_size, SYSTEM.clone())
    }

    /// Build a request directly from a host's shared font stack.
    pub fn with_family(text: Arc<str>, font_size: f32, family: Arc<str>) -> Self {
        Self {
            text,
            font_size,
            font_weight: 400.,
            family,
            align: TextAlign::Start,
            color: [0, 0, 0, 255],
            runs: Arc::default(),
            wrap: true,
            break_all: false,
            width: None,
            ellipsis: false,
            max_lines: 0,
            line_height: None,
            letter_spacing: 0.,
            italic: false,
            tabular_nums: false,
            font_revision: 0,
            raster_scale_hint: None,
            raster_unhinted: false,
        }
    }

    /// Visit each line fragment of a struck range in logical paragraph coordinates.
    /// Use the same layout as the glyphs to preserve wrapping and bidi boundaries.
    pub fn visit_strikethroughs(
        &self,
        layout: &dyn NativeParagraph,
        draw: &mut dyn FnMut([f32; 4], [u8; 4]),
    ) {
        for run in self
            .runs
            .iter()
            .filter(|r| r.strikethrough && !r.range.is_empty())
        {
            let thickness = (run.font_size / 16.).max(1.);
            for [x0, y0, x1, y1] in layout.selection_rects(run.range.clone()) {
                if x1 <= x0 || y1 <= y0 {
                    continue;
                }
                let y = (y0 + y1 - thickness) * 0.5;
                draw([x0, y, x1, y + thickness], run.color);
            }
        }
    }

    /// Cache fingerprint. Consumers must also compare the full request on a hit.
    pub fn fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.font_revision.hash(&mut h);
        self.text.hash(&mut h);
        self.family.hash(&mut h);
        self.color.hash(&mut h);
        self.font_size.to_bits().hash(&mut h);
        self.font_weight.to_bits().hash(&mut h);
        self.italic.hash(&mut h);
        self.tabular_nums.hash(&mut h);
        self.letter_spacing.to_bits().hash(&mut h);
        self.line_height.map(|(v, r)| (v.to_bits(), r)).hash(&mut h);
        self.align.hash(&mut h);
        self.width.map(f32::to_bits).hash(&mut h);
        self.max_lines.hash(&mut h);
        self.ellipsis.hash(&mut h);
        self.wrap.hash(&mut h);
        self.break_all.hash(&mut h);
        for r in self.runs.iter() {
            r.range.hash(&mut h);
            r.font_size.to_bits().hash(&mut h);
            r.font_weight.to_bits().hash(&mut h);
            r.font_italic.hash(&mut h);
            r.strikethrough.hash(&mut h);
            r.line_height.map(|(v, r)| (v.to_bits(), r)).hash(&mut h);
            r.color.hash(&mut h);
        }
        h.finish()
    }
}
/// Geometry from the same paragraph used to paint and hit-test.
#[derive(Clone, Copy, Debug, Default)]
pub struct ParagraphMetrics {
    /// Content width.
    pub width: f32,
    /// Content height.
    pub height: f32,
    /// Minimum and maximum intrinsic widths.
    pub intrinsic: [f32; 2],
    /// First and last alphabetic baseline.
    pub baselines: [Option<f32>; 2],
    /// First line height, for alignment of control indicators.
    pub first_line_height: f32,
}
/// Geometry of a laid-out paragraph, excluding its intrinsic widths.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParagraphGeometry {
    /// Content width and height in logical pixels.
    pub size: [f32; 2],
    /// First and last alphabetic baseline.
    pub baselines: [Option<f32>; 2],
    /// First line height, for alignment of control indicators.
    pub first_line_height: f32,
}

impl ParagraphGeometry {
    /// Add the intrinsic widths when a caller needs full measurement metrics.
    pub fn with_intrinsic_widths(self, intrinsic: [f32; 2]) -> ParagraphMetrics {
        let [width, height] = self.size;
        ParagraphMetrics {
            width,
            height,
            intrinsic,
            baselines: self.baselines,
            first_line_height: self.first_line_height,
        }
    }
}

impl From<ParagraphMetrics> for ParagraphGeometry {
    fn from(metrics: ParagraphMetrics) -> Self {
        Self {
            size: [metrics.width, metrics.height],
            baselines: metrics.baselines,
            first_line_height: metrics.first_line_height,
        }
    }
}
/// A native paragraph stays on the host UI thread.
pub trait NativeParagraph {
    /// Conservative glyph ink in logical coordinates (left, top, right, bottom).
    /// Unknown bounds disable ancestor viewport culling.
    fn ink_bounds(&self) -> Option<[f64; 4]> {
        None
    }

    /// Measurement in logical pixels.
    fn metrics(&self) -> ParagraphMetrics;
    /// Geometry of the current layout without measuring other line widths.
    fn geometry(&self) -> ParagraphGeometry {
        self.metrics().into()
    }
    /// UTF-8 insertion boundary nearest a local point.
    fn hit_test(&self, x: f32, y: f32) -> usize;
    /// UTF-8 range of the visual line nearest a local vertical coordinate.
    /// Providers without line geometry can return None for a logical fallback.
    fn line_range_at(&self, _y: f32) -> Option<std::ops::Range<usize>> {
        None
    }
    /// Logical caret bounds `[x0, y0, x1, y1]` at a UTF-8 insertion boundary.
    /// Providers without editing geometry may return None.
    fn caret_rect(&self, _byte: usize) -> Option<[f32; 4]> {
        None
    }
    /// Selection rectangles for a UTF-8 byte range.
    fn selection_rects(&self, range: std::ops::Range<usize>) -> Vec<[f32; 4]>;
}
/// Native text providers report rejected declarations instead of inventing metrics.
#[derive(Clone, Debug, snafu::Snafu)]
#[snafu(display("native paragraph rejected: {message}"))]
pub struct ParagraphError {
    /// Backend explanation, without logging document contents.
    pub message: String,
}
/// Installed by a host; renderer-neutral crates do not depend on a platform text backend.
pub trait ParagraphEngine {
    /// Can apply OpenType tnum across the whole paragraph, including rich spans.
    fn supports_tabular_nums(&self) -> bool {
        false
    }
    /// Supports styled spans and their visual range geometry.
    fn supports_rich_text(&self) -> bool {
        false
    }
    /// Opt into native single-line editing. Returned paragraphs must provide
    /// caret geometry at every valid UTF-8 insertion boundary.
    fn supports_editing(&self) -> bool {
        false
    }
    /// Update the physical raster scale before layout, including application zoom.
    /// Return true only when geometry-dependent caches must be invalidated.
    /// Scale-independent providers keep the default implementation.
    fn set_device_scale(&mut self, _scale: f64) -> bool {
        false
    }
    /// Stable diagnostic name.
    fn name(&self) -> &'static str;
    /// Shape, lay out and cache a complete declaration.
    fn layout(
        &mut self,
        request: Arc<ParagraphRequest>,
    ) -> Result<Rc<dyn NativeParagraph>, ParagraphError>;
    /// Cache outcome of the last successful layout, if instrumented.
    fn last_layout_cache_hit(&self) -> Option<bool> {
        None
    }
    /// Register an application font before layout.
    fn register_font(&mut self, asset: &FontAsset);
    /// Release derived paragraph caches.
    fn clear(&mut self);
}
