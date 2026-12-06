use crate::{Draw, Quad, QuadGeometry, image::ImageQuad, scene::PreparedLayer};
use peniko::{Extend, ImageAlphaType, ImageFormat, ImageQuality};
use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};

#[derive(PartialEq)]
pub(super) struct Content {
    pub(super) hash: u64,
    size: [f32; 2],
    draws: Vec<LocalDraw>,
}

#[derive(PartialEq)]
enum LocalDraw {
    Quad(LocalQuad),
    #[cfg(all(target_os = "linux", feature = "system-text"))]
    Text(LocalText),
}

#[derive(PartialEq)]
struct LocalQuad {
    quad: Quad,
    // The vertex shader adds its AA fringe in world space before subtracting
    // frame.origin. Require the projected edges to agree, including rounding.
    edges: [f32; 4],
    image: Option<LocalImage>,
}

#[derive(PartialEq)]
struct LocalImage {
    id: u64,
    size: [u32; 2],
    format: ImageFormat,
    alpha_type: ImageAlphaType,
    uv: [f32; 4],
    quality: ImageQuality,
    grayscale: bool,
    extend: [Extend; 2],
    alpha: f32,
}

#[cfg(all(target_os = "linux", feature = "system-text"))]
#[derive(PartialEq)]
struct LocalText {
    layout: u64,
    glyphs: Vec<LocalGlyph>,
    color: [f32; 4],
    clip: Option<[f32; 4]>,
    clip_radii: [f32; 4],
    clip_antialias: bool,
}

#[cfg(all(target_os = "linux", feature = "system-text"))]
#[derive(Hash, PartialEq)]
struct LocalGlyph {
    origin: [i16; 2],
    phase: u8,
}

#[cfg(all(target_os = "linux", feature = "system-text"))]
impl LocalText {
    fn new(run: crate::text::TextRun<'_>, origin: [f32; 2], size: [f32; 2]) -> Option<Self> {
        let clip = run.clip?;
        let glyphs = run.layout.glyphs();
        if glyphs.len() > 64
            || run.scale != 1.
            || run.vertical_ratio != 1.
            || run.continuous
            || run.unhinted
            || run.text_offset != [0.; 2]
            || !clip.into_iter().all(bounded)
        {
            return None;
        }
        let [ox, oy] = origin.map(f64::from);
        let glyphs: Option<Vec<_>> = glyphs
            .iter()
            .map(|glyph| {
                let x = glyph.x + run.origin[0];
                let y = glyph.y + run.origin[1];
                if ![x, y].into_iter().all(|v| v.abs() <= 8192.) {
                    return None;
                }
                let (x, phase) = crate::text_phase::horizontal(x, 0.);
                let y = crate::text_phase::vertical(y, 0.);
                Some(LocalGlyph {
                    origin: [(x - ox) as i16, (y - oy) as i16],
                    phase,
                })
            })
            .collect();
        let clip = relative_clip(clip, origin, size, run.clip_radii);
        Some(Self {
            layout: run.layout.raster_id(),
            glyphs: glyphs?,
            color: run.color,
            clip,
            clip_radii: run.clip_radii,
            clip_antialias: clip.is_some() && run.clip_antialias,
        })
    }
}

impl Content {
    pub(super) fn new(layer: &PreparedLayer) -> Option<Self> {
        let [x, y, w, h] = layer.quad.rect;
        let source = layer.scene.draw_iter();
        if source.len() == 0
            || source.len() > 8
            || ![x, y].iter().all(|v| bounded(*v) && v.fract() == 0.)
        {
            return None;
        }
        let size = [w, h];
        let mut hash = FxHasher::default();
        size.map(f32::to_bits).hash(&mut hash);
        let mut draws = Vec::with_capacity(source.len());
        let origin = [x, y];
        for item in source {
            let draw = match item {
                Draw::Quad(quad) => LocalDraw::Quad(LocalQuad::new(*quad, None, origin, size)?),
                Draw::Image(image) => LocalDraw::Quad(LocalQuad::new(
                    image.quad,
                    Some(LocalImage::new(image)?),
                    origin,
                    size,
                )?),
                #[cfg(all(target_os = "linux", feature = "system-text"))]
                Draw::Text(text) => LocalDraw::Text(LocalText::new(text, origin, size)?),
                _ => return None,
            };
            draw.hash(&mut hash);
            draws.push(draw);
        }
        Some(Self {
            hash: hash.finish(),
            size,
            draws,
        })
    }

    pub(super) fn bytes(&self) -> usize {
        let bytes =
            std::mem::size_of::<Self>() + self.draws.capacity() * std::mem::size_of::<LocalDraw>();
        #[cfg(all(target_os = "linux", feature = "system-text"))]
        let bytes = bytes
            + self
                .draws
                .iter()
                .map(|draw| match draw {
                    LocalDraw::Text(text) => {
                        text.glyphs.capacity() * std::mem::size_of::<LocalGlyph>()
                    }
                    _ => 0,
                })
                .sum::<usize>();
        bytes
    }
}

fn bounded(value: f32) -> bool {
    value.abs() <= 16384.
}

impl LocalDraw {
    fn hash(&self, hash: &mut FxHasher) {
        std::mem::discriminant(self).hash(hash);
        match self {
            Self::Quad(draw) => {
                draw.edges.map(f32::to_bits).hash(hash);
                draw.quad
                    .colors
                    .map(|rgba| rgba.map(f32::to_bits))
                    .hash(hash);
                draw.quad.border_color.map(f32::to_bits).hash(hash);
                draw.quad.border_width.to_bits().hash(hash);
                draw.image.as_ref().map(|image| image.id).hash(hash);
            }
            #[cfg(all(target_os = "linux", feature = "system-text"))]
            Self::Text(text) => {
                text.layout.hash(hash);
                text.glyphs.first().hash(hash);
                text.color.map(f32::to_bits).hash(hash);
            }
        }
    }
}

fn relative_clip(
    [cx, cy, w, h]: [f32; 4],
    [ox, oy]: [f32; 2],
    [tw, th]: [f32; 2],
    radii: [f32; 4],
) -> Option<[f32; 4]> {
    let [left, top] = [cx - ox, cy - oy];
    // A rectangular clip enclosing the tile covers all its pixel centers.
    (radii != [0.; 4] || left > 0. || top > 0. || left + w < tw || top + h < th)
        .then_some([left, top, w, h])
}

impl LocalQuad {
    fn new(
        mut quad: Quad,
        image: Option<LocalImage>,
        origin: [f32; 2],
        size: [f32; 2],
    ) -> Option<Self> {
        let [x, y, w, h] = quad.rect;
        if !matches!(quad.geometry, QuadGeometry::AxisAligned)
            || quad.material
            || quad.shadow_sigma != 0.
            || quad.shadow_smoothing != 0.
            || quad.shadow_hole.is_some()
            || !quad.rect.into_iter().all(bounded)
        {
            return None;
        }
        let [ox, oy] = origin;
        let edges = [
            (x - 1.) - ox,
            (y - 1.) - oy,
            (x + ((w + 2.) - 1.)) - ox,
            (y + ((h + 2.) - 1.)) - oy,
        ];
        let [cx, cy, cw, ch] = quad.clip?;
        if ![cx, cy, cw, ch].into_iter().all(bounded) {
            return None;
        }
        quad.clip = relative_clip([cx, cy, cw, ch], origin, size, quad.clip_radii);
        if quad.clip.is_none() {
            quad.clip_antialias = false;
        }
        quad.rect = [x - ox, y - oy, w, h];
        Some(Self { quad, edges, image })
    }
}

impl LocalImage {
    fn new(image: &ImageQuad) -> Option<Self> {
        if image.uv_transform.is_some() || image.tint.is_some() {
            return None;
        }
        let data = &image.image;
        Some(Self {
            id: data.data.id(),
            size: [data.width, data.height],
            format: data.format,
            alpha_type: data.alpha_type,
            uv: image.uv,
            quality: image.quality,
            grayscale: image.grayscale,
            extend: image.extend,
            alpha: image.alpha,
        })
    }
}
