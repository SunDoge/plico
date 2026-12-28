//! Shared measurement/drawing cache. Geometry and paint retain the same native layout.
use crate::TextSystem;

use crate::engine::rejected;
use crate::text::TextRequest;
use crate::text::atlas::{GlyphLayout, LayoutContext};
use crate::{
    NativeParagraph, ParagraphError, ParagraphGeometry, ParagraphMetrics, ParagraphRequest,
};
use std::{cell::OnceCell, num::NonZeroUsize, rc::Rc, sync::Arc};
pub(crate) struct Cache {
    pub(crate) context: LayoutContext,
    pub(crate) layouts: crate::engine::Layouts,
    prefetched: lru::LruCache<FontsetKey, ()>,
    can_prefetch: bool,
    generation: u64,
}

#[derive(PartialEq, Eq, Hash)]
struct FontsetKey {
    family: Arc<str>,
    weight: u16,
    italic: bool,
    pixels: u64,
}
pub(crate) struct Paragraph {
    pub(crate) request: Arc<ParagraphRequest>,
    layout: Rc<GlyphLayout>,
    geometry: OnceCell<ParagraphGeometry>,
    intrinsic: OnceCell<[f32; 2]>,
}
impl NativeParagraph for Paragraph {
    fn ink_bounds(&self) -> Option<[f64; 4]> {
        self.layout
            .ink_bounds()
            .map(|bounds| bounds.map(|v| v / self.layout.scale))
    }

    fn metrics(&self) -> ParagraphMetrics {
        let intrinsic = self
            .intrinsic
            .get_or_init(|| self.layout.intrinsic_widths().map(|width| width as f32));
        self.geometry().with_intrinsic_widths(*intrinsic)
    }
    fn geometry(&self) -> ParagraphGeometry {
        *self.geometry.get_or_init(|| {
            let lines = self.layout.line_metrics();
            ParagraphGeometry {
                size: self.layout.logical_size.map(|extent| extent as f32),
                baselines: [
                    lines.first().map(|line| line[4] as f32),
                    lines.last().map(|line| line[4] as f32),
                ],
                first_line_height: lines.first().map_or(0., |line| line[3] as f32),
            }
        })
    }
    fn hit_test(&self, x: f32, y: f32) -> usize {
        self.layout.hit_test(x as f64, y as f64).unwrap_or(0)
    }
    fn line_range_at(&self, y: f32) -> Option<std::ops::Range<usize>> {
        self.layout.line_range_at(f64::from(y))
    }
    fn caret_rect(&self, byte: usize) -> Option<[f32; 4]> {
        self.layout
            .caret_rect(byte)
            .map(|[x, y, w, h]| [x as f32, y as f32, (x + w) as f32, (y + h) as f32])
    }
    fn selection_rects(&self, range: std::ops::Range<usize>) -> Vec<[f32; 4]> {
        self.layout
            .selection_rects(range)
            .unwrap_or_default()
            .into_iter()
            .map(|[x, y, w, h]| [x as f32, y as f32, (x + w) as f32, (y + h) as f32])
            .collect()
    }
}

fn text_request(request: &ParagraphRequest, scale: f64) -> TextRequest<'_> {
    TextRequest {
        family: &request.family,
        size: f64::from(request.font_size),
        weight: request.font_weight as u16,
        italic: request.italic,
        scale,
        ..TextRequest::new(&request.text)
    }
}

impl Cache {
    pub(crate) const ENGINE_NAME: &'static str = "pango";

    pub(crate) fn new() -> Result<Self, ParagraphError> {
        Ok(Self {
            context: LayoutContext::new().map_err(|e| rejected(e.to_string()))?,
            layouts: crate::engine::Layouts::default(),
            prefetched: lru::LruCache::new(NonZeroUsize::new(16).unwrap()),
            can_prefetch: true,
            generation: 0,
        })
    }
    fn prefetch_next_scale(
        &mut self,
        request: &ParagraphRequest,
        density: f64,
        previous: &GlyphLayout,
    ) {
        if !self.can_prefetch || !request.text.is_ascii() || !request.runs.is_empty() {
            return;
        }
        // The retained text raster watch uses eight density steps per octave.
        let next = density * (1.0_f64 / 8.).exp2();
        let pixels = f64::from(request.font_size) * next;
        if pixels > 512. {
            return;
        }
        let weight = request.font_weight as u16;
        let key = FontsetKey {
            family: request.family.clone(),
            weight,
            italic: request.italic,
            pixels: pixels.to_bits(),
        };
        if self.prefetched.put(key, ()).is_some() {
            return;
        }
        let native = text_request(request, next);
        self.context.prefetch_latin_font(&native, previous);
        self.can_prefetch = false;
    }
    pub(crate) fn layout(
        &mut self,
        request: Arc<ParagraphRequest>,
        scale: f64,
    ) -> Result<Rc<Paragraph>, ParagraphError> {
        self.cached_layout(request, scale)
    }

    pub(crate) fn shape(
        &mut self,
        request: ParagraphRequest,
        scale: f64,
    ) -> Result<(Paragraph, usize), ParagraphError> {
        tracing::trace!(
            target: "plico::perf::paragraph",
            text_bytes = request.text.len(),
            font_size = request.font_size,
            wrapping = request.wrap,
            width = request.width,
            scale,
            "native paragraph cache miss"
        );
        if request.max_lines != 0 && request.ellipsis && request.text.contains('\n') {
            return Err(rejected(format!(
                "unsupported paragraph: runs={} spacing={} line_height={:?} max_lines={} ellipsis={} align={:?}",
                request.runs.len(),
                request.letter_spacing,
                request.line_height,
                request.max_lines,
                request.ellipsis,
                request.align
            )));
        }
        let mut native = text_request(&request, scale);
        native.width = if request.wrap || request.ellipsis {
            request.width.filter(|v| *v != f32::INFINITY).map(f64::from)
        } else {
            None
        };
        let options = crate::text::atlas::LayoutOptions {
            tabular_nums: request.tabular_nums,
            break_all: request.wrap && request.break_all,
            alignment: request.align,
            ellipsis: request.ellipsis && (!request.wrap || request.max_lines > 0),
            max_lines: request.max_lines,
            letter_spacing: request.letter_spacing as f64,
            line_height: request
                .line_height
                .map(|(v, multiplier)| if multiplier { v * request.font_size } else { v })
                .map(f64::from),
        };
        let spans: Vec<_> = request
            .runs
            .iter()
            .map(|r| {
                if !r.font_weight.is_finite() || !(1. ..=1000.).contains(&r.font_weight) {
                    return Err(rejected("invalid span font weight"));
                }
                Ok(crate::text::atlas::LayoutSpan {
                    range: r.range.clone(),
                    size: f64::from(r.font_size),
                    weight: r.font_weight as u16,
                    italic: r.font_italic,
                    line_height: r
                        .line_height
                        .map(|(v, relative)| f64::from(if relative { v * r.font_size } else { v })),
                    color: r.color,
                })
            })
            .collect::<Result<_, _>>()?;
        let layout = Rc::new(
            self.context
                .layout_rich(&native, options, &spans)
                .map_err(|e| rejected(e.to_string()))?,
        );
        let payload_bytes = size_of::<(Paragraph, usize)>()
            + layout.rust_payload_bytes()
            + request.text.len()
            + request.family.len()
            + request.runs.len() * size_of::<crate::TextRun>();
        let p = Paragraph {
            request: Arc::new(request),
            // Measuring intrinsic widths requires two additional Pango
            // layouts. Keep the laid-out geometry usable without them.
            geometry: OnceCell::new(),
            intrinsic: OnceCell::new(),
            layout,
        };
        Ok((p, payload_bytes))
    }

    pub(crate) fn backend_stats(&self) -> crate::ParagraphCacheStats {
        crate::ParagraphCacheStats::default()
    }

    pub(crate) fn clear(&mut self) {
        self.layouts.entries.clear();
        self.prefetched.clear();
        self.generation = self.generation.wrapping_add(1);
    }
}

impl TextSystem {
    /// Invalidation generation of derived font data.
    pub fn generation(&self) -> u64 {
        self.cache.borrow().generation
    }

    /// Retain Pango glyphs from the same layout used for editing.
    pub fn glyph_layout(
        &mut self,
        request: Arc<ParagraphRequest>,
        scale: f64,
    ) -> Result<Rc<GlyphLayout>, ParagraphError> {
        let paragraph = self.cache.borrow_mut().layout(request, scale)?;
        Ok(paragraph.layout.clone())
    }

    /// Allow one speculative font lookup during this frame.
    pub fn begin_font_prefetch(&mut self) {
        self.cache.borrow_mut().can_prefetch = true;
    }

    /// Warm the next raster scale during a transform animation.
    pub fn prefetch_motion_font(
        &mut self,
        request: &ParagraphRequest,
        density: f64,
        previous: &GlyphLayout,
    ) {
        self.cache
            .borrow_mut()
            .prefetch_next_scale(request, density, previous);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn request(value: &str) -> Arc<ParagraphRequest> {
        Arc::new(ParagraphRequest::new(value, 16.))
    }
    #[test]
    #[ignore = "requires system fonts"]
    fn paragraph_payload_budget_evicts_without_invalidating_live_layouts() {
        let mut cache = Cache::new().unwrap();
        let first = cache.layout(request("AAA"), 1.).unwrap();
        cache.layouts.byte_limit = cache.layouts.entries.stats().1 * 2;
        cache.layout(request("BBB"), 1.).unwrap();
        cache.layout(request("CCC"), 1.).unwrap();
        assert!(cache.layouts.entries.stats().0 <= 2);
        assert!(cache.layouts.entries.stats().1 <= cache.layouts.byte_limit);
        assert!(cache.layouts.evictions > 0);
        assert!(first.caret_rect(1).is_some());
        let hits = cache.layouts.hits;
        cache.layout(request("CCC"), 1.).unwrap();
        assert_eq!(cache.layouts.hits, hits + 1);
        cache.clear();
        assert_eq!(cache.layouts.entries.stats().1, 0);
        assert!(first.caret_rect(1).is_some());
        cache.layouts.byte_limit = 1;
        let uncached = cache
            .layout(request("Large uncached paragraph"), 1.)
            .unwrap();
        assert_eq!(cache.layouts.entries.stats().0, 0);
        assert_eq!(cache.layouts.entries.stats().1, 0);
        assert!(uncached.geometry.get().is_none());
        let geometry = uncached.geometry();
        assert!(geometry.size[0] > 0.);
        assert!(uncached.intrinsic.get().is_none());
        let measured = uncached.metrics();
        assert_eq!(geometry, measured.into());
        assert!(measured.intrinsic[1] >= measured.intrinsic[0]);
        assert_eq!(uncached.intrinsic.get(), Some(&measured.intrinsic));
    }
}
