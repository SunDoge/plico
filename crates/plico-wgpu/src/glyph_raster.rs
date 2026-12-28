//! Cache records for already-shaped glyph runs, shared by outline rasterizers.

use crate::{Error, Result, image::premultiplied_rgba};
use kurbo::Rect;
use peniko::ImageData;
use plico_renderer::PaintCommand;
use std::{
    borrow::Cow,
    hash::{Hash, Hasher},
};

pub(crate) const MAX_RASTER_BYTES: usize = 64 * 1024 * 1024;
pub(crate) type RasterCache<K> = crate::byte_lru::ByteLru<u64, Raster<K>>;

#[derive(PartialEq)]
pub(crate) struct RasterKey<'a, Scale, Embolden, Glyph: Clone> {
    pub font: u64,
    pub index: u32,
    pub size: Scale,
    pub coordinates: Cow<'a, [i16]>,
    pub glyph_transform: [Scale; 6],
    pub embolden: Embolden,
    pub hint: bool,
    pub color: [f32; 4],
    pub glyphs: Cow<'a, [Glyph]>,
}

impl<Scale, Embolden, Glyph: Clone> RasterKey<'_, Scale, Embolden, Glyph> {
    pub fn payload_bytes(&self) -> usize {
        size_of_val(self.glyphs.as_ref()) + size_of_val(self.coordinates.as_ref())
    }

    // Both rasterizers retain the glyph positions and variation axes with the bitmap.
    pub fn store(
        self,
        cache: &mut RasterCache<RasterKey<'static, Scale, Embolden, Glyph>>,
        id: u64,
        origin: [i32; 2],
        size: [u32; 2],
        rgba: Vec<u8>,
    ) -> ImageData
    where
        Glyph: 'static,
    {
        let bytes = rgba.len() + self.payload_bytes();
        let image = premultiplied_rgba(size, rgba);
        cache.put(
            id,
            Raster {
                key: self.into_owned(),
                origin,
                image: image.clone(),
            },
            bytes,
            MAX_RASTER_BYTES,
        );
        image
    }

    pub fn into_owned(self) -> RasterKey<'static, Scale, Embolden, Glyph>
    where
        Glyph: 'static,
    {
        RasterKey {
            coordinates: Cow::Owned(self.coordinates.into_owned()),
            glyphs: Cow::Owned(self.glyphs.into_owned()),
            ..self
        }
    }

    pub fn cache_id<Bits: Hash>(
        &self,
        size: Bits,
        geometry: impl IntoIterator<Item = Bits>,
        position: impl Fn(&Glyph) -> (u32, Bits, Bits),
    ) -> u64 {
        let mut hash = rustc_hash::FxHasher::default();
        self.font.hash(&mut hash);
        self.index.hash(&mut hash);
        size.hash(&mut hash);
        self.hint.hash(&mut hash);
        self.coordinates.hash(&mut hash);
        for value in geometry {
            value.hash(&mut hash);
        }
        for value in self.color {
            value.to_bits().hash(&mut hash);
        }
        for glyph in self.glyphs.iter() {
            position(glyph).hash(&mut hash);
        }
        hash.finish()
    }
}

pub(crate) struct Raster<Key> {
    pub key: Key,
    pub image: ImageData,
    origin: [i32; 2],
}

impl<Key> Raster<Key> {
    pub fn clipped_image(&self, shift: [f64; 2], clip: Rect) -> (Option<ImageData>, Rect) {
        let ink = translated_bounds(shift, self.origin, [self.image.width, self.image.height]);
        let image = (!ink.intersect(clip).is_zero_area()).then(|| self.image.clone());
        (image, ink)
    }
}

pub(crate) trait RasterGlyph {
    const NATIVE: bool;

    fn positioned(id: u32, x: f64, y: f64) -> Self;
}

/// Geometry shared by the outline rasterizers. Keep f64 positions up to
/// the boundary where the portable scaler needs its f32 cache key.
pub(crate) struct Run<'a> {
    pub font: &'a peniko::FontData,
    pub font_size: f32,
    pub coordinates: &'a [i16],
    pub embolden: kurbo::Vec2,
    pub color: [f32; 4],
    pub hint: bool,
    pub shift: [f64; 2],
    pub scale: f64,
    pub matrix: [f64; 6],
}

impl<'a> Run<'a> {
    pub fn prepare<G: RasterGlyph>(
        command: &'a PaintCommand,
        scratch: &mut Vec<G>,
    ) -> Result<Option<Run<'a>>> {
        let PaintCommand::GlyphRun {
            font,
            font_size,
            hint,
            normalized_coords: coords,
            embolden,
            style,
            brush,
            brush_alpha,
            transform,
            glyph_transform,
            glyphs,
            offset,
        } = command
        else {
            return Err(Error::unsupported(0, "expected positioned glyphs"));
        };
        let native = G::NATIVE;
        let over_limit = glyphs.len() > 100_000 || font.data.len() > 1024 * 1024 * 1024;
        if native {
            if coords.len() > 64 || coords.iter().any(|v| !(-16384..=16384).contains(v)) {
                return Err(Error::invalid(
                    "positioned glyph coordinates require at most 64 normalized axes in [-1, 1]",
                ));
            }
            if over_limit {
                return Err(Error::invalid(format!(
                    "positioned glyph/font resource limit: {} glyphs, {} font bytes",
                    glyphs.len(),
                    font.data.len()
                )));
            }
        } else if glyphs.is_empty() {
            return Ok(None);
        } else if over_limit
            || coords.len() > 64
            || glyphs
                .iter()
                .any(|g| g.id > u32::from(u16::MAX) || !g.x.is_finite() || !g.y.is_finite())
        {
            return Err(Error::invalid("positioned glyph resource limit exceeded"));
        }
        if !matches!(style, peniko::Style::Fill(_)) {
            return Err(Error::unsupported(0, "positioned glyph stroke"));
        }
        let invalid_weight = !embolden.is_finite() || embolden.x < 0. || embolden.y < 0.;
        if native && (invalid_weight || embolden.x.max(embolden.y) > f64::from(*font_size) * 2.) {
            return Err(Error::unsupported(
                0,
                "invalid positioned glyph emboldening",
            ));
        }
        let peniko::Brush::Solid(color) = brush else {
            return Err(Error::unsupported(0, "non-solid positioned glyph brush"));
        };
        let [a, b, c, d, x, y] = transform.as_coeffs();
        let scale = crate::glyph_transform::glyph_scale(a, b);
        let valid_alpha = (0. ..=1.).contains(brush_alpha);
        let mut color = color.components;
        if native {
            if !valid_alpha {
                return Err(Error::unsupported(0, "invalid glyph brush alpha"));
            }
            let determinant = a * d - b * c;
            if !transform.is_finite() || !determinant.is_finite() || determinant.abs() < 1e-12 {
                return Err(Error::invalid(
                    "positioned glyph run has a nonfinite or singular transform",
                ));
            }
        } else if !transform.is_finite()
            || !scale.is_finite()
            || scale <= f64::EPSILON
            || !valid_alpha
            || !font_size.is_finite()
            || *font_size <= 0.
            || invalid_weight
            || color.iter().any(|value| !value.is_finite())
        {
            return Err(Error::invalid(
                "invalid positioned glyph transform or alpha",
            ));
        }
        color[3] *= brush_alpha;
        let first = if native && *embolden != kurbo::Vec2::ZERO {
            None
        } else {
            glyphs.first()
        };
        let shift = raster_origin(transform.as_coeffs(), first, *offset);
        // Reuse the physical-position buffer for lookups, like MyGO's
        // retained painter glyphRun scratch. Only cache inserts own a copy.
        scratch.clear();
        scratch.extend(glyphs.iter().map(|glyph| {
            let [gx, gy] = [f64::from(glyph.x), f64::from(glyph.y)];
            G::positioned(
                glyph.id,
                a * gx + c * gy + (x - shift[0]),
                b * gx + d * gy + (y - shift[1]),
            )
        }));
        let matrix = crate::glyph_transform::normalized_glyph_transform(
            [a, b, c, d],
            scale,
            *glyph_transform,
        );
        Ok(Some(Run {
            font,
            font_size: *font_size,
            coordinates: coords,
            embolden: *embolden,
            color,
            hint: *hint,
            shift,
            scale,
            matrix,
        }))
    }
}

/// Anchor the raster on whole pixels at rest, leaving the animation's
/// fractional translation to the sampler instead of the font rasterizer.
fn raster_origin(
    [a, b, c, d, x, y]: [f64; 6],
    first: Option<&plico_renderer::Glyph>,
    [dx, dy]: [f64; 2],
) -> [f64; 2] {
    let (x, y) = (x - dx, y - dy);
    let [left, top] = if let Some(first) = first {
        let [gx, gy] = [f64::from(first.x), f64::from(first.y)];
        [(a * gx + c * gy + x).floor(), (b * gx + d * gy + y).floor()]
    } else {
        [x.floor(), y.floor()]
    };
    [left + dx, top + dy]
}

pub(crate) fn translated_bounds(
    shift: [f64; 2],
    [x, y]: [i32; 2],
    [width, height]: [u32; 2],
) -> Rect {
    let left = shift[0] + f64::from(x);
    let top = shift[1] + f64::from(y);
    Rect::new(left, top, left + f64::from(width), top + f64::from(height))
}
