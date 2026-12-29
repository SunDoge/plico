//! System-shaped glyphs and a fixed-budget, phase-quantized raster atlas.
use cairo::{Context, Format, HintStyle, ImageSurface, ScaledFont};
use pango::prelude::*;
use pangocairo::prelude::PangoCairoFontExt;
use std::{cell::RefCell, collections::HashMap, num::NonZeroUsize, rc::Rc};

mod leading;
use leading::Leading;

#[cfg(test)]
mod tests;

/// Atlas width and maximum height in physical texels.
pub const ATLAS_SIZE: u32 = 2048;
const UNIT: f64 = pango::SCALE as f64;
/// Errors shared with the native text service.
pub type Result<T> = std::result::Result<T, super::Error>;

#[derive(Clone, Debug)]
/// A system-resolved glyph retaining its font and physical position.
pub struct Glyph {
    /// Explicit span foreground; None uses the draw foreground.
    pub foreground: Option<[u8; 4]>,
    font: pango::Font,
    id: u32,
    /// Physical horizontal glyph origin.
    pub x: f64,
    /// Physical baseline, including shaping offset.
    pub y: f64,
    /// Physical ink x/y/width/height relative to the glyph baseline origin.
    pub ink_bounds: [f64; 4],
    // Drop after the native font.
    _fonts: Rc<RefCell<super::fonts::Fonts>>,
}
#[derive(Clone, Copy)]
/// Raster resource and placement relative to a glyph origin.
pub struct Entry {
    /// Atlas x, y, width and height.
    pub rect: [u32; 4],
    /// Raster offset from the baseline origin.
    pub origin: [i32; 2],
    /// Whether the glyph contains intrinsic color independent of foreground tint.
    pub colored: bool,
}
/// Positions are physical pixels; metrics are logical pixels from the same layout.
#[derive(Clone, Debug)]
pub struct GlyphLayout {
    raster_id: u64,
    clip: Option<LineClip>,
    leading: Leading,
    native: pango::Layout,
    source: String,
    glyphs: Vec<Glyph>,
    ink_bounds: Option<[f64; 4]>,
    /// Logical width and height, including whitespace.
    pub logical_size: [f64; 2],
    /// Logical first-line baseline.
    pub baseline: f64,
    /// Count of missing glyphs after system fallback.
    pub missing_glyphs: u32,
    /// Device scale used for shaping and rasterization.
    pub scale: f64,
    // Drop after the native layout and its glyphs, including empty paragraphs.
    _fonts: Rc<RefCell<super::fonts::Fonts>>,
}
#[derive(Clone, Debug)]
struct LineClip {
    end: usize,
    lines: usize,
    caret: [f64; 4],
}
/// Fixed-budget atlas. The caller may recycle storage at a frame boundary.
/// Four horizontal raster phases; vertical raster origins are pixel-aligned.
pub struct Atlas {
    shaper: LayoutContext,
    raster_glyph: pango::GlyphString,
    entries: HashMap<(pango::Font, u32, u8, bool), Entry>,
    unhinted_fonts: lru::LruCache<pango::Font, ScaledFont>,
    /// Premultiplied RGBA8 rows with a fixed ATLAS_SIZE stride in texels.
    pub pixels: Vec<u8>,
    cursor: [u32; 2],
    row_height: u32,
    dirty: Vec<[u32; 4]>,
    /// Monotonic raster/cache generation counter.
    pub revision: usize,
    /// Cumulative glyph rectangle bytes rasterized.
    pub rasterized_bytes: usize,
}
impl Atlas {
    /// Create a private system-font context with grayscale AA and medium hinting.
    pub fn new() -> Result<Self> {
        let shaper = LayoutContext::new()?;
        let mut raster_glyph = pango::GlyphString::new();
        raster_glyph.set_size(1);
        Ok(Self {
            shaper,
            raster_glyph,
            entries: HashMap::new(),
            unhinted_fonts: lru::LruCache::new(NonZeroUsize::new(64).unwrap()),
            pixels: Vec::new(),
            cursor: [2, 2],
            row_height: 0,
            dirty: Vec::new(),
            revision: 0,
            rasterized_bytes: 0,
        })
    }
    /// Convenience shaping with the comparison font family and unit scale.
    pub fn shape(&self, text: &str, size: f64, weight: u16) -> Result<Vec<Glyph>> {
        let mut request = super::TextRequest::new(text);
        request.family = "Noto Sans, Noto Sans CJK SC, sans-serif";
        request.size = size;
        request.weight = weight;
        Ok(self.layout(&request)?.glyphs)
    }
    /// Shape once; retaining the layout does not retain a second atlas allocation.
    pub fn layout(&self, request: &super::TextRequest<'_>) -> Result<GlyphLayout> {
        self.shaper.layout(request)
    }
    /// Areas changed since the previous upload; each rectangle occurs only on a cache miss.
    pub fn take_dirty(&mut self) -> Vec<[u32; 4]> {
        std::mem::take(&mut self.dirty)
    }
    /// Rasterize or retrieve a glyph at one of four horizontal subpixel phases.
    pub fn get(&mut self, glyph: &Glyph, phase: u8) -> Result<Entry> {
        self.get_with_hinting(glyph, phase, true)
    }
    /// Rasterize the retained glyph with or without pixel-grid fitting.
    pub fn get_with_hinting(&mut self, glyph: &Glyph, phase: u8, hint: bool) -> Result<Entry> {
        if phase >= 4 {
            return Err(super::Error::InvalidRequest);
        }
        let key = (glyph.font.clone(), glyph.id, phase, hint);
        if let Some(entry) = self.entries.get(&key) {
            return Ok(*entry);
        }
        // Pango paints special IDs itself (e.g. missing-glyph boxes).
        let unhinted = if !hint
            && glyph.id != pango::ffi::PANGO_GLYPH_EMPTY
            && glyph.id & pango::ffi::PANGO_GLYPH_UNKNOWN_FLAG == 0
        {
            self.unhinted_font(&glyph.font)?
        } else {
            None
        };
        let string = &mut self.raster_glyph;
        string.glyph_info_mut()[0].set_glyph(glyph.id);
        let geometry = string.glyph_info_mut()[0].geometry_mut();
        geometry.set_width(0);
        geometry.set_x_offset(0);
        geometry.set_y_offset(0);
        let [x, y, w, h] = if let Some(font) = &unhinted {
            let ink = font.glyph_extents(&[cairo::Glyph::new(glyph.id.into(), 0., 0.)]);
            font.status()
                .map_err(|source| super::Error::Cairo { source })?;
            [ink.x_bearing(), ink.y_bearing(), ink.width(), ink.height()]
        } else {
            let (ink, _) = string.extents(&glyph.font);
            [ink.x(), ink.y(), ink.width(), ink.height()].map(|v| f64::from(v) / UNIT)
        };
        let left = x.floor() as i32 - 2;
        let top = y.floor() as i32 - 2;
        let width = w.ceil() as u32 + 6;
        let height = h.ceil() as u32 + 6;
        if self.cursor[0] + width + 2 > ATLAS_SIZE {
            self.cursor = [2, self.cursor[1] + self.row_height + 2];
            self.row_height = 0;
        }
        if width + 4 > ATLAS_SIZE || self.cursor[1] + height + 2 > ATLAS_SIZE {
            return Err(super::Error::AtlasFull);
        }
        let mut draw = |surface: &ImageSurface, shade| -> Result<()> {
            let cr = Context::new(surface).map_err(|source| super::Error::Cairo { source })?;
            cr.set_source_rgba(shade, shade, shade, 1.);
            let x = -left as f64 + phase as f64 / 4.;
            let y = -top as f64;
            if let Some(font) = &unhinted {
                cr.set_scaled_font(font);
                cr.show_glyphs(&[cairo::Glyph::new(glyph.id.into(), x, y)])
                    .map_err(|source| super::Error::Cairo { source })?;
            } else {
                cr.move_to(x, y);
                pangocairo::functions::show_glyph_string(&cr, &glyph.font, string);
            }
            Ok(())
        };
        let mut surface = ImageSurface::create(Format::ARgb32, width as i32, height as i32)
            .map_err(|source| super::Error::Cairo { source })?;
        draw(&surface, 1.)?;
        surface.flush();
        let stride = surface.stride() as usize;
        let data = surface
            .data()
            .map_err(|source| super::Error::Pixels { source })?;
        let row_bytes = width as usize * 4;
        let atlas_stride = ATLAS_SIZE as usize * 4;
        // Like MyGO internal/scene/atlas.go Grow (492277acc), keep
        // existing glyph coordinates. Only grow vertically so rows never move.
        let needed = self.cursor[1] + height + 2;
        if needed as usize * atlas_stride > self.pixels.len() {
            let rows = needed.next_power_of_two().max(128);
            self.pixels.resize(rows as usize * atlas_stride, 0);
        }
        let atlas_x = self.cursor[0] as usize * 4;
        let atlas_y = self.cursor[1] as usize;
        let mut colored = false;
        let mut has_ink = false;
        let source_rows = data.chunks_exact(stride).take(height as usize);
        let atlas_rows = self.pixels[atlas_y * atlas_stride..].chunks_exact_mut(atlas_stride);
        // Copy tight rows like MyGO's Cairo raster path, preserving native
        // premultiplied color and avoiding per-pixel strided indexing.
        for (src, dst) in source_rows.zip(atlas_rows) {
            let (src, _) = src[..row_bytes].as_chunks::<4>();
            let (dst, _) = dst[atlas_x..atlas_x + row_bytes].as_chunks_mut::<4>();
            for (&pixel, out) in src.iter().zip(dst) {
                let [a, r, g, b] = u32::from_ne_bytes(pixel).to_be_bytes();
                colored |= (r != g) | (g != b);
                has_ink |= pixel != [0; 4];
                *out = [r, g, b, a];
            }
        }
        // A color glyph can be entirely grayscale (e.g. a white/black symbol).
        // RGB equality alone cannot distinguish it from a tintable mask. Probe
        // with black foreground: fixed-color pixels stay unchanged, while a
        // monochrome glyph follows the foreground. This is cold-cache work only.
        if !colored && has_ink {
            let mut black = ImageSurface::create(Format::ARgb32, width as i32, height as i32)
                .map_err(|source| super::Error::Cairo { source })?;
            draw(&black, 0.)?;
            black.flush();
            let black_stride = black.stride() as usize;
            let black_data = black
                .data()
                .map_err(|source| super::Error::Pixels { source })?;
            colored = data
                .chunks_exact(stride)
                .zip(black_data.chunks_exact(black_stride))
                .take(height as usize)
                .any(|(white, black)| {
                    let (white, _) = white[..row_bytes].as_chunks::<4>();
                    let (black, _) = black[..row_bytes].as_chunks::<4>();
                    white
                        .iter()
                        .zip(black)
                        .any(|(&light, &dark)| light != [0; 4] && light == dark)
                });
        }
        let entry = Entry {
            rect: [self.cursor[0], self.cursor[1], width, height],
            origin: [left, top],
            colored,
        };
        self.cursor[0] += width + 2;
        self.row_height = self.row_height.max(height);
        self.revision += 1;
        self.rasterized_bytes += (width * height * 4) as usize;
        self.dirty.push(entry.rect);
        self.entries.insert(key, entry);
        Ok(entry)
    }

    fn unhinted_font(&mut self, font: &pango::Font) -> Result<Option<ScaledFont>> {
        if let Some(cached) = self.unhinted_fonts.get(font) {
            return Ok(Some(cached.clone()));
        }
        let Some(native) = font
            .dynamic_cast_ref::<pangocairo::Font>()
            .and_then(|f| f.scaled_font())
        else {
            return Ok(None);
        };
        let mut options = native
            .font_options()
            .map_err(|source| super::Error::Cairo { source })?;
        options.set_hint_style(HintStyle::None);
        let scaled = ScaledFont::new(
            &native.font_face(),
            &native.font_matrix(),
            &native.ctm(),
            &options,
        )
        .map_err(|source| super::Error::Cairo { source })?;
        self.unhinted_fonts.put(font.clone(), scaled.clone());
        Ok(Some(scaled))
    }
}
impl Atlas {
    /// Allocated rows, zero until the first rasterization.
    pub fn height(&self) -> u32 {
        (self.pixels.len() / (ATLAS_SIZE as usize * 4)) as u32
    }

    /// Recycle storage at a frame boundary. Previously generated atlas UVs are invalid;
    /// positioned layouts remain usable and will regenerate their glyph rectangles.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.pixels.fill(0);
        self.cursor = [2, 2];
        self.row_height = 0;
        self.dirty.clear();
        if !self.pixels.is_empty() {
            self.dirty.push([0, 0, ATLAS_SIZE, self.height()]);
        }
        self.revision += 1;
    }
    /// Current number of cached font/glyph/phase entries.
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }
}

impl GlyphLayout {
    /// Identity of the immutable shaped glyph stream. Clones carry the same
    /// identity, and a newly shaped stream receives a different one.
    pub fn raster_id(&self) -> u64 {
        self.raster_id
    }

    /// Font-resolved glyph positions in physical pixels.
    pub fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }

    /// The union of nonempty glyph ink in physical pixels, as min/max coordinates.
    pub fn ink_bounds(&self) -> Option<[f64; 4]> {
        self.ink_bounds
    }

    /// Rust-owned source and glyph-vector capacity; excludes opaque Pango/font data.
    pub fn rust_payload_bytes(&self) -> usize {
        self.source.capacity() + self.glyphs.capacity() * size_of::<Glyph>()
    }

    /// Original UTF-8 text used by both glyph drawing and editing geometry.
    pub fn text(&self) -> &str {
        &self.source
    }
    /// Convert a native-platform UTF-16 offset. Reject half-surrogate positions.
    pub fn byte_from_utf16(&self, offset: usize) -> Option<usize> {
        let mut units = 0;
        for (byte, ch) in self.source.char_indices() {
            if units == offset {
                return Some(byte);
            }
            units += ch.len_utf16();
            if units > offset {
                return None;
            }
        }
        (units == offset).then_some(self.source.len())
    }
    /// Convert a valid document UTF-8 byte boundary to native UTF-16 units.
    pub fn utf16_from_byte(&self, byte: usize) -> Option<usize> {
        self.source.get(..byte).map(|s| s.encode_utf16().count())
    }
    /// Logical caret x/y/width/height from the same native layout as glyphs.
    /// Use a one-physical-pixel caret and apply the widget's window transform once.
    pub fn caret_rect(&self, byte: usize) -> Option<[f64; 4]> {
        if !self.source.is_char_boundary(byte) {
            return None;
        }
        if let Some(clip) = &self.clip {
            if byte > clip.end {
                return None;
            }
            if byte == clip.end {
                return Some(clip.caret);
            }
        }
        let (strong, _) = self.native.cursor_pos(byte as i32);
        let index = match self.leading {
            Leading::Native => 0,
            Leading::Fixed { .. } => self.native.index_to_line_x(byte as i32, false).0 as usize,
        };
        let [y, height] = self.leading.bounds(index, &strong, self.scale);
        Some([
            strong.x() as f64 / UNIT / self.scale,
            y,
            1. / self.scale,
            height,
        ])
    }
    /// Original UTF-8 range of the visual line nearest a logical y coordinate.
    pub fn line_range_at(&self, y: f64) -> Option<std::ops::Range<usize>> {
        if !y.is_finite() {
            return None;
        }
        let mut iter = self.native.iter();
        let mut last = None;
        let mut count = 0;
        loop {
            if self.clip.as_ref().is_some_and(|clip| count >= clip.lines) {
                break;
            }
            if let Some(line) = iter.line_readonly() {
                let (_, bounds) = iter.line_extents();
                let start = line.start_index().max(0) as usize;
                let end = start + line.length().max(0) as usize;
                let end = self.clip.as_ref().map_or(end, |clip| end.min(clip.end));
                last = Some(start.min(end)..end);
                let [top, height] = self.leading.bounds(count, &bounds, self.scale);
                if y < top + height {
                    break;
                }
            }
            count += 1;
            if !iter.next_line() {
                break;
            }
        }
        last
    }
    /// Logical-position hit test, returning a UTF-8 byte boundary (not glyph index).
    pub fn hit_test(&self, x: f64, y: f64) -> Option<usize> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let (_, index, trailing) = self.native.xy_to_index(
            (x * self.scale * UNIT) as i32,
            self.leading.native_y(&self.native, y, self.scale)?,
        );
        let index = index.max(0) as usize;
        let rest = self.source.get(index..)?;
        let byte = index
            + rest
                .char_indices()
                .nth(trailing.max(0) as usize)
                .map_or(rest.len(), |(i, _)| i);
        Some(self.clip.as_ref().map_or(byte, |clip| byte.min(clip.end)))
    }
    /// Native bidi-aware selection fragments in logical coordinates. Input uses
    /// UTF-8 bytes; platform adapters convert UTF-16 only at their boundary.
    pub fn selection_rects(&self, range: std::ops::Range<usize>) -> Option<Vec<[f64; 4]>> {
        if range.start > range.end || self.source.get(range.clone()).is_none() {
            return None;
        }
        if range.is_empty() {
            return Some(Vec::new());
        }
        let mut iter = self.native.iter();
        let mut rects = Vec::new();
        let mut index = 0;
        loop {
            if let Some(line) = iter.line_readonly() {
                let start = line.start_index() as usize;
                if self.clip.as_ref().is_some_and(|clip| start >= clip.end) {
                    break;
                }
                let end = start + line.length() as usize;
                if range.start < end && range.end > start {
                    let (_, bounds) = iter.line_extents();
                    let [y, height] = self.leading.bounds(index, &bounds, self.scale);
                    let ranges =
                        line.x_ranges(range.start.max(start) as i32, range.end.min(end) as i32);
                    for pair in ranges.as_chunks::<2>().0 {
                        rects.push([
                            pair[0].min(pair[1]) as f64 / UNIT / self.scale,
                            y,
                            (pair[1] - pair[0]).abs() as f64 / UNIT / self.scale,
                            height,
                        ]);
                    }
                }
            }
            index += 1;
            if !iter.next_line() {
                break;
            }
        }
        Some(rects)
    }
}
impl GlyphLayout {
    /// Candidate-window anchor in logical layout coordinates. During composition,
    /// anchor to the marked range's start on the caret's visual line; otherwise
    /// use the active caret. Input offsets are UTF-8 bytes, validated before use.
    pub fn ime_candidate_rect(
        &self,
        caret: usize,
        marked: Option<std::ops::Range<usize>>,
    ) -> Option<[f64; 4]> {
        self.caret_rect(caret)?;
        let anchor = if let Some(marked) = marked {
            if self.source.get(marked.clone()).is_none()
                || !marked.contains(&caret) && caret != marked.end
            {
                return None;
            }
            let (line, _) = self.native.index_to_line_x(caret as i32, false);
            let start = self.native.line_readonly(line)?.start_index() as usize;
            marked.start.max(start)
        } else {
            caret
        };
        self.caret_rect(anchor)
    }
}

/// Native font/layout service without bitmap atlas allocation. Reuse it for
/// measurement and retain its layouts for drawing and editing geometry.
pub struct LayoutContext {
    context: pango::Context,
    fonts: Rc<RefCell<super::fonts::Fonts>>,
}

fn font_style(italic: bool) -> pango::Style {
    if italic {
        pango::Style::Italic
    } else {
        pango::Style::Normal
    }
}

fn font_weight(weight: u16) -> pango::Weight {
    // SAFETY: Pango permits numeric OpenType weights, validated on input.
    // gtk-rs preserves unrecognized PangoWeight values in its unknown variant.
    unsafe { pango::glib::translate::from_glib(i32::from(weight)) }
}

impl super::TextRequest<'_> {
    pub(super) fn font_description(&self) -> pango::FontDescription {
        let mut font = pango::FontDescription::new();
        font.set_family(self.family);
        font.set_absolute_size(self.size * self.scale * UNIT);
        font.set_weight(font_weight(self.weight));
        font.set_style(font_style(self.italic));
        font
    }
}

impl LayoutContext {
    /// Create an isolated system-font context with the same raster policy as Atlas.
    pub fn new() -> Result<Self> {
        let map = pangocairo::FontMap::for_font_type(cairo::FontType::FontTypeFt).ok_or(
            super::Error::FontCollection {
                reason: "FreeType Pango font map unavailable",
            },
        )?;
        Ok(Self {
            context: super::system::layout_context(&map)?,
            fonts: Rc::new(RefCell::new(super::fonts::Fonts::new())),
        })
    }
    /// Register an in-memory application font in this context only.
    /// Existing layouts/glyphs keep the backing font alive when this context drops.
    pub fn register_font(&mut self, bytes: &[u8], alias: Option<&str>) -> Result<()> {
        let map = self
            .context
            .font_map()
            .ok_or(super::Error::InvalidRequest)?;
        self.fonts.borrow_mut().add(&map, bytes, alias)?;
        self.context.changed();
        Ok(())
    }
    /// Start matching a Latin font on the Fontconfig worker without shaping.
    pub fn prefetch_latin_font(&self, request: &super::TextRequest<'_>, previous: &GlyphLayout) {
        if pango::version() < 15600 {
            return;
        }
        let mut desc = request.font_description();
        let base_language = self
            .context
            .language()
            .unwrap_or_else(pango::Language::default);
        let _ = self.context.load_fontset(&desc, &base_language);
        if !base_language.includes_script(pango::Script::Latin) {
            let _ = self
                .context
                .load_fontset(&desc, &pango::Language::from_string("en"));
        }
        // Pango can also load the resolved face to obtain line metrics.
        if let Some(glyph) = previous.glyphs.first()
            && let Some(family) = glyph.font.describe().family()
            && family.as_str() != request.family
        {
            desc.set_family(&family);
            let _ = self.context.load_fontset(&desc, &base_language);
        }
    }
    /// Shape once using the default start alignment and no line truncation.
    pub fn layout(&self, request: &super::TextRequest<'_>) -> Result<GlyphLayout> {
        self.layout_styled(request, LayoutOptions::default())
    }
    /// Shape with native alignment, ellipsis and visible-line clipping.
    pub fn layout_styled(
        &self,
        request: &super::TextRequest<'_>,
        options: LayoutOptions,
    ) -> Result<GlyphLayout> {
        self.layout_rich(request, options, &[])
    }
    /// Shape UTF-8 range overrides in the same paragraph used for editing geometry.
    pub fn layout_rich(
        &self,
        request: &super::TextRequest<'_>,
        options: LayoutOptions,
        spans: &[LayoutSpan],
    ) -> Result<GlyphLayout> {
        let mut validation = request.clone();
        if validation.width == Some(0.) {
            validation.width = None;
        }
        super::validate(&validation)?;
        let layout = pango::Layout::new(&self.context);
        let description = request.font_description();
        layout.set_font_description(Some(&description));
        layout.set_text(request.text);
        layout.set_wrap(if options.break_all {
            pango::WrapMode::Char
        } else {
            pango::WrapMode::WordChar
        });
        layout.set_alignment(match options.alignment {
            Alignment::Center => pango::Alignment::Center,
            Alignment::End => pango::Alignment::Right,
            Alignment::Start | Alignment::Justify => pango::Alignment::Left,
        });
        layout.set_justify(matches!(options.alignment, Alignment::Justify));
        if !options.letter_spacing.is_finite()
            || options.letter_spacing.abs() > 16384.
            || options
                .line_height
                .is_some_and(|v| !v.is_finite() || v <= 0. || v > 16384.)
        {
            return Err(super::Error::InvalidRequest);
        }
        let attrs = pango::AttrList::new();
        if options.tabular_nums {
            attrs.insert(pango::AttrFontFeatures::new("tnum=1"));
        }
        if options.letter_spacing != 0. {
            attrs.insert(pango::AttrInt::new_letter_spacing(
                (options.letter_spacing * request.scale * UNIT).round() as i32,
            ));
        }
        for span in spans {
            if request.text.get(span.range.clone()).is_none()
                || span.range.end > u32::MAX as usize
                || !crate::engine::valid_font_size(span.size)
                || !(1..=1000).contains(&span.weight)
                || span
                    .line_height
                    .is_some_and(|h| !h.is_finite() || h <= 0. || h > 16384.)
            {
                return Err(super::Error::InvalidRequest);
            }
        }
        // Resolve overlaps once. Pango's absolute/relative line-height attributes
        // are distinct types, so inserting overlapping overrides directly would
        // leave stale absolute heights underneath later natural-height spans.
        let mut events = Vec::with_capacity(spans.len() * 2);
        for (index, span) in spans
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.range.is_empty())
        {
            events.push((span.range.start, true, index));
            events.push((span.range.end, false, index));
        }
        events.sort_unstable();
        let mut active = std::collections::BTreeSet::new();
        let mut resolved = Vec::new();
        let mut cursor = 0;
        while cursor < events.len() {
            let start = events[cursor].0;
            while cursor < events.len() && events[cursor].0 == start {
                let (_, entering, index) = events[cursor];
                if entering {
                    active.insert(index);
                } else {
                    active.remove(&index);
                }
                cursor += 1;
            }
            if let (Some(&index), Some(&(end, _, _))) = (active.last(), events.get(cursor)) {
                let mut span = spans[index].clone();
                span.range = start..end;
                resolved.push(span);
            }
        }
        let leading = Leading::new(
            &self.context,
            &description,
            request.scale,
            options.line_height,
            &resolved,
        );
        if let (Leading::Native, Some(height)) = (leading, options.line_height) {
            attrs.insert(pango::AttrInt::new_line_height_absolute(
                (height * request.scale * UNIT).round() as i32,
            ));
        }
        for span in &resolved {
            let insert = |mut attr: pango::Attribute| {
                attr.set_start_index(span.range.start as u32);
                attr.set_end_index(span.range.end as u32);
                attrs.change(attr);
            };
            insert(
                pango::AttrSize::new_size_absolute(
                    (span.size * request.scale * UNIT).round() as i32
                )
                .into(),
            );
            insert(pango::AttrInt::new_weight(font_weight(span.weight)).into());
            insert(pango::AttrInt::new_style(font_style(span.italic)).into());
            insert(
                pango::AttrColor::new_foreground(
                    u16::from(span.color[0]) * 257,
                    u16::from(span.color[1]) * 257,
                    u16::from(span.color[2]) * 257,
                )
                .into(),
            );
            insert(pango::AttrInt::new_foreground_alpha(u16::from(span.color[3]) * 257).into());
            if matches!(leading, Leading::Fixed { .. }) {
                continue;
            }
            if let Some(height) = span.line_height.or(options.line_height) {
                insert(
                    pango::AttrInt::new_line_height_absolute(
                        (height * request.scale * UNIT).round() as i32,
                    )
                    .into(),
                );
            } else {
                insert(pango::AttrFloat::new_line_height(1.).into());
            }
        }
        layout.set_attributes(Some(&attrs));
        if options.ellipsis {
            layout.set_ellipsize(pango::EllipsizeMode::End);
            layout.set_height(-(options.max_lines.max(1).min(i32::MAX as usize) as i32));
        }
        if let Some(width) = request.width {
            layout.set_width((width * request.scale * UNIT).round() as i32);
        }
        let mut clip = if !options.ellipsis && options.max_lines > 0 {
            i32::try_from(options.max_lines)
                .ok()
                .and_then(|n| layout.line_readonly(n))
                .map(|line| LineClip {
                    end: line.start_index() as usize,
                    lines: options.max_lines,
                    caret: [0.; 4],
                })
        } else {
            None
        };
        let mut clipped_size = [0_f64; 2];
        let mut iter = layout.iter();
        let mut glyphs = Vec::new();
        let mut line_index = 0;
        loop {
            if let Some(clip) = &mut clip {
                let line = iter.line_readonly().unwrap();
                if line.start_index() as usize >= clip.end {
                    break;
                }
                let (_, bounds) = iter.line_extents();
                clipped_size[0] = clipped_size[0].max(bounds.width() as f64 / UNIT / request.scale);
                let [y, height] = leading.bounds(line_index, &bounds, request.scale);
                clipped_size[1] = y + height;
                clip.caret = [
                    line.index_to_x(clip.end as i32, false) as f64 / UNIT / request.scale,
                    y,
                    1. / request.scale,
                    height,
                ];
            }
            if let Some(run) = iter.run_readonly() {
                let (_, logical) = iter.run_extents();
                let baseline = match leading {
                    Leading::Native => iter.baseline() as f64 / UNIT,
                    Leading::Fixed { height, baseline } => {
                        (baseline + line_index as f64 * height) * request.scale
                    }
                };
                let font = run.item().analysis().font();
                let mut x = logical.x() as f64 / UNIT;
                let string = run.glyph_string();
                for (info, cluster) in string.glyph_info().iter().zip(string.log_clusters()) {
                    let byte = (run.item().offset() + cluster) as usize;
                    let g = info.geometry();
                    let (ink, _) = font.glyph_extents(info.glyph());
                    glyphs.push(Glyph {
                        _fonts: self.fonts.clone(),
                        foreground: resolved
                            .get(resolved.partition_point(|s| s.range.end <= byte))
                            .filter(|s| s.range.contains(&byte))
                            .map(|s| s.color),
                        font: font.clone(),
                        id: info.glyph(),
                        ink_bounds: [
                            ink.x() as f64 / UNIT,
                            ink.y() as f64 / UNIT,
                            ink.width() as f64 / UNIT,
                            ink.height() as f64 / UNIT,
                        ],
                        x: x + g.x_offset() as f64 / UNIT,
                        y: baseline + g.y_offset() as f64 / UNIT,
                    });
                    x += g.width() as f64 / UNIT;
                }
            } else {
                // Pango emits an empty run at the end of every visual line.
                line_index += 1;
            }
            if !iter.next_run() {
                break;
            }
        }
        let (width, height) = layout.size();
        let logical_size = if clip.is_some() {
            clipped_size
        } else {
            [
                width as f64 / UNIT / request.scale,
                match leading {
                    Leading::Native => height as f64 / UNIT / request.scale,
                    Leading::Fixed { height, .. } => height * line_index as f64,
                },
            ]
        };
        let ink_bounds = glyphs
            .iter()
            .filter_map(|glyph| {
                let [x, y, width, height] = glyph.ink_bounds;
                (width > 0. && height > 0.).then(|| {
                    let left = glyph.x + x;
                    let top = glyph.y + y;
                    [left, top, left + width, top + height]
                })
            })
            .reduce(|[left, top, right, bottom], glyph| {
                [
                    left.min(glyph[0]),
                    top.min(glyph[1]),
                    right.max(glyph[2]),
                    bottom.max(glyph[3]),
                ]
            });
        static NEXT_RASTER_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Ok(GlyphLayout {
            raster_id: NEXT_RASTER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            clip,
            leading,
            _fonts: self.fonts.clone(),
            native: layout.clone(),
            source: request.text.into(),
            glyphs,
            ink_bounds,
            logical_size,
            baseline: match leading {
                Leading::Native => layout.baseline() as f64 / UNIT / request.scale,
                Leading::Fixed { baseline, .. } => baseline,
            },
            missing_glyphs: layout.unknown_glyphs_count() as u32,
            scale: request.scale,
        })
    }
}
impl GlyphLayout {
    /// Logical line rectangles and baseline: x, y, width, height, baseline.
    pub fn line_metrics(&self) -> Vec<[f64; 5]> {
        let mut iter = self.native.iter();
        let mut lines = Vec::new();
        loop {
            let (_, r) = iter.line_extents();
            let [y, height] = self.leading.bounds(lines.len(), &r, self.scale);
            lines.push([
                r.x() as f64 / UNIT / self.scale,
                y,
                r.width() as f64 / UNIT / self.scale,
                height,
                match self.leading {
                    Leading::Native => iter.baseline() as f64 / UNIT / self.scale,
                    Leading::Fixed { baseline, .. } => baseline + y,
                },
            ]);
            if self
                .clip
                .as_ref()
                .is_some_and(|clip| lines.len() >= clip.lines)
                || !iter.next_line()
            {
                break;
            }
        }
        lines
    }
    /// Word-wrap minimum and unwrapped maximum intrinsic widths, in logical pixels.
    pub fn intrinsic_widths(&self) -> [f64; 2] {
        let minimum = self.native.copy();
        minimum.set_ellipsize(pango::EllipsizeMode::None);
        if minimum.wrap() != pango::WrapMode::Char {
            minimum.set_wrap(pango::WrapMode::Word);
        }
        minimum.set_width(0);
        let maximum = self.native.copy();
        maximum.set_ellipsize(pango::EllipsizeMode::None);
        maximum.set_width(-1);
        [
            minimum.size().0 as f64 / UNIT / self.scale,
            maximum.size().0 as f64 / UNIT / self.scale,
        ]
    }
}

/// Logical paragraph alignment, honoring Pango's automatic base direction.
pub use crate::TextAlign as Alignment;
/// Native paragraph presentation options beyond the basic glyph request.
#[derive(Clone, Copy, Debug, Default)]
pub struct LayoutOptions {
    /// Enable OpenType tabular figures.
    pub tabular_nums: bool,
    /// Prefer grapheme boundaries over word boundaries when wrapping.
    pub break_all: bool,
    /// Alignment inside the available width.
    pub alignment: Alignment,
    /// Ellipsize the final visible line; currently one native paragraph.
    pub ellipsis: bool,
    /// Maximum visible lines; zero is unlimited without ellipsis and one with it.
    pub max_lines: usize,
    /// Extra logical pixels between characters.
    pub letter_spacing: f64,
    /// Absolute logical line-box height. Uniform heights keep a common primary-font
    /// baseline across fallback runs. Mixed heights and None use native metrics.
    pub line_height: Option<f64>,
}

/// Complete style override for one UTF-8 range. Later spans take precedence.
#[derive(Clone, Debug)]
pub struct LayoutSpan {
    /// Byte range in the paragraph, on UTF-8 boundaries.
    pub range: std::ops::Range<usize>,
    /// Logical font size.
    pub size: f64,
    /// Numeric OpenType weight.
    pub weight: u16,
    /// Italic face selection.
    pub italic: bool,
    /// Absolute logical line height, if overridden.
    pub line_height: Option<f64>,
    /// Straight RGBA foreground.
    pub color: [u8; 4],
}

#[cfg(test)]
mod rich_tests {
    use super::*;
    #[test]
    #[ignore = "requires system fonts"]
    fn overlapping_spans_equal_explicit_disjoint_styles_and_validate_utf8() {
        let context = LayoutContext::new().unwrap();
        let request = crate::text::TextRequest::new("AB日本CD");
        let outer = LayoutSpan {
            range: 0..10,
            size: 18.,
            weight: 700,
            italic: true,
            line_height: Some(48.),
            color: [255, 0, 0, 255],
        };
        let inner = LayoutSpan {
            range: 2..8,
            size: 24.,
            weight: 400,
            italic: false,
            line_height: None,
            color: [0, 0, 255, 128],
        };
        let nested = context
            .layout_rich(
                &request,
                LayoutOptions::default(),
                &[outer.clone(), inner.clone()],
            )
            .unwrap();
        let mut left = outer.clone();
        left.range = 0..2;
        let mut right = outer;
        right.range = 8..10;
        let flat = context
            .layout_rich(
                &request,
                LayoutOptions::default(),
                &[left, inner.clone(), right],
            )
            .unwrap();
        assert_eq!(nested.logical_size, flat.logical_size);
        assert_eq!(nested.line_metrics(), flat.line_metrics());
        assert_eq!(nested.glyphs.len(), flat.glyphs.len());
        for (a, b) in nested.glyphs.iter().zip(&flat.glyphs) {
            assert_eq!(
                (a.id, a.x, a.y, a.foreground),
                (b.id, b.x, b.y, b.foreground)
            );
        }
        assert!(
            nested
                .glyphs
                .iter()
                .any(|g| g.foreground == Some(inner.color))
        );
        let mut invalid = inner;
        invalid.range.start = 3;
        assert!(
            context
                .layout_rich(&request, LayoutOptions::default(), &[invalid])
                .is_err()
        );
    }
}

#[cfg(test)]
mod font_tests {
    use super::*;
    const FONT: &[u8] =
        include_bytes!("../../../../backend/examples/web-preview/public/DejaVuSans.ttf");

    #[test]
    fn small_text_keeps_fractional_advances_across_display_scales() {
        let mut context = LayoutContext::new().unwrap();
        let mut request = crate::text::TextRequest::new("01234567890123456789");
        request.family = "Plico fractional advance test";
        request.size = 13.;
        context.register_font(FONT, Some(request.family)).unwrap();
        let width = context.layout(&request).unwrap().logical_size[0];
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            request.scale = scale;
            let layout = context.layout(&request).unwrap();
            assert!((layout.logical_size[0] - width).abs() < 0.05, "{scale}x");
            assert!(layout.glyphs().iter().any(|glyph| glyph.x.fract() != 0.));
            for (byte, glyph) in layout.glyphs().iter().enumerate() {
                let [x, y, _, h] = layout.caret_rect(byte).unwrap();
                assert!((x * scale - glyph.x).abs() < 0.01);
                assert_eq!(layout.hit_test(x, y + h / 2.), Some(byte));
            }
        }
    }

    #[test]
    #[ignore = "requires system fonts"]
    fn private_memory_font_alias_isolated_and_survives_context_drop() {
        let mut request = crate::text::TextRequest::new("WiABC");
        request.family = "Plico Private Native Font Test";
        request.size = 20.;
        let unrelated = LayoutContext::new().unwrap();
        let before = unrelated.layout(&request).unwrap();
        // Observe the actual resolved file, rather than relying on a family-name
        // match that might also succeed through system fallback.
        #[link(name = "pangoft2-1.0")]
        unsafe extern "C" {
            fn pango_fc_font_get_pattern(
                font: *mut std::ffi::c_void,
            ) -> *mut fontconfig_sys::FcPattern;
        }
        let layout = {
            let mut context = LayoutContext::new().unwrap();
            context.register_font(FONT, Some(request.family)).unwrap();
            let layout = context.layout(&request).unwrap();
            use pango::glib::translate::ToGlibPtr;
            // SAFETY: this context explicitly creates FreeType Pango fonts; the
            // borrowed pattern and its file string are valid while the font lives.
            unsafe {
                let font: *mut pango::ffi::PangoFont = layout.glyphs[0].font.to_glib_none().0;
                let pattern = pango_fc_font_get_pattern(font.cast());
                let mut path = std::ptr::null_mut();
                assert_eq!(
                    fontconfig_sys::FcPatternGetString(pattern, c"file".as_ptr(), 0, &mut path),
                    fontconfig_sys::FcResultMatch
                );
                assert!(
                    std::ffi::CStr::from_ptr(path.cast())
                        .to_bytes()
                        .starts_with(b"/proc/self/fd/")
                );
            }
            assert!(
                layout.glyphs.iter().all(|g| g
                    .font
                    .describe()
                    .family()
                    .unwrap()
                    .contains("DejaVu"))
            );
            layout
        };
        let after = unrelated.layout(&request).unwrap();
        assert_eq!(before.logical_size, after.logical_size);
        assert_eq!(
            before.glyphs[0].font.describe(),
            after.glyphs[0].font.describe()
        );
        let mut atlas = Atlas::new().unwrap();
        assert!(
            layout
                .glyphs
                .iter()
                .any(|g| atlas.get(g, 0).unwrap().rect[2] > 0)
        );
        let mut invalid = LayoutContext::new().unwrap();
        assert!(invalid.register_font(&[0, 1, 2, 3], None).is_err());
    }
}

#[cfg(test)]
mod line_clip_tests {
    use super::*;
    #[test]
    #[ignore = "requires system fonts"]
    fn line_clipping_preserves_shaped_prefix_and_bounds_editing_geometry() {
        let context = LayoutContext::new().unwrap();
        for content in [
            "\nsecond line after an empty first line 日本語",
            "alpha beta gamma delta epsilon zeta eta theta",
            "first\n\nthird 日本語\nfourth",
            "مرحبا بالعالم هذا نص طويل لاختبار الأسطر",
        ] {
            for scale in [1., 1.25, 2.] {
                let mut request = crate::text::TextRequest::new(content);
                request.width = Some(110.);
                request.size = 16.;
                request.scale = scale;
                let full = context.layout(&request).unwrap();
                let lines = full.line_metrics();
                assert!(lines.len() > 1);
                let mut iter = full.native.iter();
                for bounds in &lines {
                    let line = iter.line_readonly().unwrap();
                    let start = line.start_index() as usize;
                    let end = start + line.length() as usize;
                    assert_eq!(
                        full.line_range_at(bounds[1] + bounds[3] / 2.),
                        Some(start..end)
                    );
                    assert!(content.is_char_boundary(start) && content.is_char_boundary(end));
                    iter.next_line();
                }
                assert!(full.line_range_at(f64::NAN).is_none());
                assert_eq!(full.line_range_at(-100.), full.line_range_at(lines[0][1]));
                let last = lines.last().unwrap();
                assert_eq!(
                    full.line_range_at(1e6),
                    full.line_range_at(last[1] + last[3] / 2.)
                );
                for limit in [1, 2, 99] {
                    let clipped = context
                        .layout_styled(
                            &request,
                            LayoutOptions {
                                max_lines: limit,
                                ..Default::default()
                            },
                        )
                        .unwrap();
                    assert_eq!(clipped.line_metrics(), lines[..limit.min(lines.len())]);
                    for (a, b) in clipped.glyphs.iter().zip(&full.glyphs) {
                        assert_eq!((a.id, a.x, a.y, &a.font), (b.id, b.x, b.y, &b.font));
                    }
                    if let Some(clip) = &clipped.clip {
                        let last = clipped.line_metrics().last().copied().unwrap();
                        assert_eq!(clipped.logical_size[1], last[1] + last[3]);
                        let caret = clipped.caret_rect(clip.end).unwrap();
                        assert!(caret[1] < clipped.logical_size[1]);
                        assert_eq!(clipped.hit_test(0., 1e6), Some(clip.end));
                        assert!(
                            clipped
                                .selection_rects(0..content.len())
                                .unwrap()
                                .iter()
                                .all(|r| r[1] + r[3] <= clipped.logical_size[1] + 0.001)
                        );
                        for offset in content
                            .char_indices()
                            .map(|(i, _)| i)
                            .filter(|i| *i > clip.end)
                        {
                            assert!(clipped.caret_rect(offset).is_none());
                        }
                        let expected_count = {
                            let mut iter = full.native.iter();
                            let mut count = 0;
                            loop {
                                if iter.line_readonly().unwrap().start_index() as usize >= clip.end
                                {
                                    break;
                                }
                                if let Some(run) = iter.run_readonly() {
                                    count += run.glyph_string().glyph_info().len();
                                }
                                if !iter.next_run() {
                                    break;
                                }
                            }
                            count
                        };
                        assert_eq!(clipped.glyphs.len(), expected_count);
                    } else {
                        assert_eq!(clipped.glyphs.len(), full.glyphs.len());
                    }
                }
            }
        }
    }
}
