//! Cached resvg raster fallback for retained SVG trees. No Vello scene translation.
use crate::byte_lru::ByteLru;
use crate::{Error, Result};
use peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};
use plico_renderer::SvgDocument;
use std::sync::Arc;
struct Raster {
    _document: SvgDocument,
    image: ImageData,
}
pub(crate) struct SvgRasterSize {
    input: [u32; 2],
    pub(crate) output: [u32; 2],
    ticks: u16,
}

impl SvgRasterSize {
    pub(crate) fn new(width: u32, height: u32, ticks: u16) -> Result<Self> {
        let ticks = ticks % 5760;
        // MyGO ui/svg.go drawIcon: pad the rotated footprint and keep its
        // parity so the artwork center lands on the original pixel phase.
        let (cw, ch) = if ticks == 0 {
            (width, height)
        } else {
            let (sin, cos) = (f64::from(ticks) / 16.).to_radians().sin_cos();
            let extent = |main: u32, cross: u32| {
                let n =
                    (f64::from(main) * cos.abs() + f64::from(cross) * sin.abs()).ceil() as u64 + 2;
                (n + ((n ^ u64::from(main)) & 1)).min(u64::from(u32::MAX)) as u32
            };
            (extent(width, height), extent(height, width))
        };
        if width == 0
            || height == 0
            || cw > 16384
            || ch > 16384
            || u64::from(cw) * u64::from(ch) * 4 > 64 * 1024 * 1024
        {
            return Err(Error::InvalidInput {
                reason: "SVG raster exceeds dimensions/64 MiB limit".into(),
            });
        }
        Ok(Self {
            input: [width, height],
            output: [cw, ch],
            ticks,
        })
    }
}

pub(crate) struct SvgCache {
    entries: ByteLru<(usize, u32, u32, u16), Raster>,
}
impl Default for SvgCache {
    fn default() -> Self {
        Self {
            entries: ByteLru::new(128),
        }
    }
}
impl SvgCache {
    pub fn stats(&self) -> (usize, usize) {
        self.entries.stats()
    }
    #[tracing::instrument(level = "debug", target = "plico::perf", name = "wgpu.svg", skip_all)]
    pub fn raster(&mut self, document: &SvgDocument, raster: SvgRasterSize) -> Result<ImageData> {
        let size = document.0.size();
        let [width, height] = raster.input;
        let [cw, ch] = raster.output;
        let ticks = raster.ticks;
        let key = (Arc::as_ptr(&document.0) as usize, width, height, ticks);
        if let Some(entry) = self.entries.get(&key) {
            return Ok(entry.image.clone());
        }
        let mut pixmap =
            resvg::tiny_skia::Pixmap::new(cw, ch).ok_or_else(|| Error::InvalidInput {
                reason: "SVG raster allocation failed".into(),
            })?;
        resvg::render(
            &document.0,
            resvg::tiny_skia::Transform::from_translate(cw as f32 * 0.5, ch as f32 * 0.5)
                .pre_rotate(f32::from(ticks) / 16.)
                .pre_translate(-(width as f32) * 0.5, -(height as f32) * 0.5)
                .pre_scale(width as f32 / size.width(), height as f32 / size.height()),
            &mut pixmap.as_mut(),
        );
        let pixels = pixmap.take();
        let bytes = pixels.len();
        let image = ImageData {
            data: Blob::new(Arc::new(pixels)),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::AlphaPremultiplied,
            width: cw,
            height: ch,
        };
        self.entries.put(
            key,
            Raster {
                _document: document.clone(),
                image: image.clone(),
            },
            bytes,
            64 * 1024 * 1024,
        );
        Ok(image)
    }
}
