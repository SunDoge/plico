//! Bounded native raster fallback for externally shaped glyph runs.
use crate::byte_lru::ByteLru;
use crate::glyph_raster::{RasterCache, RasterGlyph, RasterKey, Run, translated_bounds};
use crate::{Error, Result};
use kurbo::Rect;
use peniko::ImageData;
use plico_renderer::PaintCommand;
use plico_text::text::positioned::{Font, Glyph, RasterStyle};
use std::{borrow::Cow, num::NonZeroUsize};

impl RasterGlyph for Glyph {
    const NATIVE: bool = true;
    fn positioned(id: u32, x: f64, y: f64) -> Self {
        Self { id, x, y }
    }
}

type Key<'a> = RasterKey<'a, f64, [f64; 2], Glyph>;

struct MeasuredInk {
    key: Key<'static>,
    bounds: Option<([i32; 2], [u32; 2])>,
}

#[derive(plico_renderer::Defaults)]
pub(crate) struct GlyphCache {
    #[initial(lru::LruCache::new(NonZeroUsize::new(32).unwrap()))]
    fonts: lru::LruCache<(u64, u32, Vec<i16>), Font>,
    #[initial(RasterCache::sparse(crate::POSITIONED_GLYPH_RASTERS))]
    rasters: RasterCache<Key<'static>>,
    #[initial(ByteLru::new(4096))]
    measured_ink: ByteLru<u64, MeasuredInk>,
    glyph_scratch: Vec<Glyph>,
    font_bytes: usize,
    sources: rustc_hash::FxHashMap<u64, (usize, usize)>,
}

impl GlyphCache {
    // A short pause should not make a visible window pay for every Cairo
    // glyph again. Keep the MRU bitmaps and small native font working sets.
    // Explicit trims and occlusion still discard the entire cache.
    pub(crate) fn trim_visible(&mut self) {
        self.rasters.trim_to_bytes(4 * 1024 * 1024);
        self.measured_ink.clear();
        self.glyph_scratch = Vec::new();
        if self.font_bytes > 1024 * 1024 {
            self.fonts.clear();
            self.sources.clear();
            self.font_bytes = 0;
        }
    }

    #[cfg(feature = "system-text")]
    pub(crate) fn measure_ink(&mut self, command: &PaintCommand) -> Option<Rect> {
        let Some((_, ink)) = self.raster(command, Rect::ZERO).ok()? else {
            return Some(Rect::ZERO);
        };
        // The same extents size the Cairo draw bitmap. Pad for differences in
        // the outward rounding at fractional translation and clip AA.
        Some(ink.inflate(2., 2.))
    }

    pub fn stats(&self) -> (usize, usize, usize, usize) {
        let (rasters, pixel_bytes) = self.rasters.stats();
        (self.fonts.len(), self.font_bytes, rasters, pixel_bytes)
    }

    pub fn raster(
        &mut self,
        command: &PaintCommand,
        clip: Rect,
    ) -> Result<Option<(Option<ImageData>, Rect)>> {
        let Some(run) = Run::prepare(command, &mut self.glyph_scratch)? else {
            return Ok(None);
        };
        let (font, shift) = (run.font, run.shift);
        let key = Key {
            font: font.data.id(),
            index: font.index,
            size: f64::from(run.font_size) * run.scale,
            coordinates: Cow::Borrowed(run.coordinates),
            glyph_transform: {
                let [a, b, c, d, e, f] = run.matrix;
                [a, b, c, d, e * run.scale, f * run.scale]
            },
            embolden: [run.embolden.x, run.embolden.y],
            hint: run.hint,
            color: run.color,
            glyphs: Cow::Borrowed(&self.glyph_scratch),
        };
        let id = key.cache_id(
            key.size.to_bits(),
            key.glyph_transform
                .into_iter()
                .chain(key.embolden)
                .map(f64::to_bits),
            |glyph| (glyph.id, glyph.x.to_bits(), glyph.y.to_bits()),
        );
        if let Some(raster) = self.rasters.get(&id)
            && raster.key == key
        {
            return Ok(Some(raster.clipped_image(shift, clip)));
        }
        if let Some(measured) = self.measured_ink.get(&id)
            && measured.key == key
        {
            let Some((origin, size)) = measured.bounds else {
                return Ok(None);
            };
            let ink = translated_bounds(shift, origin, size);
            if ink.intersect(clip).is_zero_area() {
                return Ok(Some((None, ink)));
            }
        }
        let font_id = (font.data.id(), font.index, run.coordinates.to_vec());
        if !self.fonts.contains(&font_id) {
            let bytes = font.data.len();
            let native = Font::from_shared_variations(
                std::rc::Rc::new(font.data.clone()),
                font.index,
                run.coordinates,
            )
            .map_err(|source| Error::Text { source })?;
            let added = if self.sources.contains_key(&font_id.0) {
                0
            } else {
                bytes
            };
            while self.font_bytes + added > 1024 * 1024 * 1024
                || self.fonts.len() == self.fonts.cap().get()
            {
                let Some(((source, _, _), _)) = self.fonts.pop_lru() else {
                    break;
                };
                let info = self.sources.get_mut(&source).unwrap();
                info.0 -= 1;
                if info.0 == 0 {
                    self.font_bytes -= info.1;
                    self.sources.remove(&source);
                }
            }
            let source = self.sources.entry(font_id.0).or_insert_with(|| {
                self.font_bytes += bytes;
                (0, bytes)
            });
            source.0 += 1;
            self.fonts.put(font_id.clone(), native);
        }
        let mut clipped = None;
        let Some(bitmap) = self
            .fonts
            .get(&font_id)
            .unwrap()
            .raster_if(
                &key.glyphs,
                RasterStyle {
                    size: key.size,
                    hint: key.hint,
                    color: key.color,
                    matrix: key.glyph_transform,
                    embolden: key.embolden,
                },
                |origin, size| {
                    let ink = translated_bounds(shift, origin, size);
                    if ink.intersect(clip).is_zero_area() {
                        clipped = Some((origin, size));
                        return false;
                    }
                    true
                },
            )
            .map_err(|source| Error::Text { source })?
        else {
            let result =
                clipped.map(|(origin, size)| (None, translated_bounds(shift, origin, size)));
            if clip.is_zero_area() {
                let bytes = size_of::<MeasuredInk>() + key.payload_bytes();
                self.measured_ink.put(
                    id,
                    MeasuredInk {
                        key: key.into_owned(),
                        bounds: clipped,
                    },
                    bytes,
                    4 * 1024 * 1024,
                );
            }
            return Ok(result);
        };
        let rect = translated_bounds(shift, bitmap.origin, bitmap.size);
        let image = key.store(
            &mut self.rasters,
            id,
            bitmap.origin,
            bitmap.size,
            bitmap.rgba,
        );
        Ok(Some((Some(image), rect)))
    }
}
