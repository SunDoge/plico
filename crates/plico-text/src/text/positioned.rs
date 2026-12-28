//! Raster pre-shaped glyph IDs with their original font bytes and positions.
//! This does not perform fallback, shaping or advance calculation.
use super::Error;
type Result<T> = std::result::Result<T, Error>;
mod outline;
#[cfg(test)]
mod outline_tests;

use cairo::{
    Antialias, Context, FontOptions, Format, HintMetrics, HintStyle, ImageSurface, Matrix,
    ScaledFont,
};
use lru::LruCache;
use snafu::ResultExt;
use std::{
    borrow::Borrow,
    cell::{OnceCell, RefCell},
    num::NonZeroUsize,
    rc::Rc,
};

type ScaledFonts = LruCache<([u64; 6], bool), ScaledFont>;
#[derive(Clone)]
struct SharedBytes(Rc<dyn AsRef<[u8]>>);
impl Borrow<[u8]> for SharedBytes {
    fn borrow(&self) -> &[u8] {
        self.0.as_ref().as_ref()
    }
}
static FONT_BYTES: cairo::UserDataKey<cairo::freetype::Face<SharedBytes>> =
    cairo::UserDataKey::new();

/// A physical-pixel baseline position in a previously shaped font face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    /// Font-specific glyph index, not a Unicode codepoint.
    pub id: u32,
    /// Physical horizontal baseline origin.
    pub x: f64,
    /// Physical vertical baseline origin.
    pub y: f64,
}
/// Premultiplied RGBA8 coverage at the original requested positions.
pub struct Bitmap {
    /// Integer offset relative to the caller's glyph coordinate system.
    pub origin: [i32; 2],
    /// Width and height in physical pixels.
    pub size: [u32; 2],
    /// Tightly packed premultiplied RGBA8, with no row padding.
    pub rgba: Vec<u8>,
}

/// Shared raster parameters for a positioned glyph run in physical pixels.
pub struct RasterStyle {
    /// Font size in physical pixels.
    pub size: f64,
    /// Enable grid fitting for small text.
    pub hint: bool,
    /// Straight sRGB color and alpha.
    pub color: [f32; 4],
    /// Affine transform of each glyph relative to its own baseline position.
    pub matrix: [f64; 6],
    /// Synthetic weight expansion along each axis.
    pub embolden: [f64; 2],
}
/// Thread-confined native face owning its in-memory font data. Collection face
/// indices and normalized variable coordinates are explicit. Per-glyph matrices
/// support synthetic skew; geometric emboldening is not implemented.
pub struct Font {
    scaled_fonts: RefCell<ScaledFonts>,
    design_font: OnceCell<Option<ScaledFont>>,
    masks: OnceCell<RefCell<outline::Masks>>,
    face: cairo::FontFace,
    native: cairo::freetype::Face<SharedBytes>,
    outline_fast_path: bool,
    _library: cairo::freetype::Library,
}
impl Font {
    /// Open owned font bytes without writing an asset to a temporary file.
    pub fn from_bytes(bytes: Vec<u8>, index: u32) -> Result<Self> {
        Self::from_shared(Rc::new(bytes), index)
    }
    /// Retain a shared font allocation or mapping without copying its contents.
    /// Collection sources are limited to 1 GiB; raster output remains 64 MiB.
    pub fn from_shared(bytes: Rc<dyn AsRef<[u8]>>, index: u32) -> Result<Self> {
        Self::from_shared_variations(bytes, index, &[])
    }
    /// Open an immutable face instance using normalized OpenType F2Dot14
    /// coordinates, in axis order. Coordinates are applied before Cairo owns
    /// the face; existing cached instances are never mutated.
    pub fn from_shared_variations(
        bytes: Rc<dyn AsRef<[u8]>>,
        index: u32,
        coordinates: &[i16],
    ) -> Result<Self> {
        if coordinates.len() > 64 || coordinates.iter().any(|v| !(-16384..=16384).contains(v)) {
            return Err(Error::InvalidRequest);
        }
        let length = bytes.as_ref().as_ref().len();
        snafu::ensure!(
            (1..=1024 * 1024 * 1024).contains(&length),
            super::InvalidRequestSnafu
        );
        let library = cairo::freetype::Library::init().context(super::FreeTypeSnafu)?;
        let mut native = library
            .new_memory_face2(
                SharedBytes(bytes),
                isize::try_from(index).map_err(|_| Error::InvalidRequest)?,
            )
            .context(super::FreeTypeSnafu)?;
        if !coordinates.is_empty()
            && (coordinates.iter().any(|v| *v != 0)
                || native.raw().face_flags & cairo::freetype::ffi::FT_FACE_FLAG_MULTIPLE_MASTERS
                    != 0)
        {
            let values: Vec<cairo::freetype::ffi::FT_Fixed> = coordinates
                .iter()
                .map(|v| cairo::freetype::ffi::FT_Fixed::from(*v) * 4)
                .collect();
            // SAFETY: the face is uniquely configured before being handed to
            // Cairo, values remain alive through this synchronous call, and
            // count matches the initialized 16.16 buffer length.
            let error = unsafe {
                cairo::freetype::ffi::FT_Set_Var_Blend_Coordinates(
                    native.raw_mut() as cairo::freetype::ffi::FT_Face,
                    values.len() as u32,
                    values.as_ptr(),
                )
            };
            if error != 0 {
                return Err(Error::FreeType {
                    source: cairo::freetype::Error::from(error),
                });
            }
        }
        // SAFETY: FreeType opened this live face. The user-data owner below
        // retains a cloned Face (and shared bytes/library) for Cairo's entire
        // face lifetime, including references held by Cairo's own caches.
        // This mirrors cairo-rs create_from_ft, generalized to shared byte owners.
        let face = unsafe {
            cairo::FontFace::from_raw_full(cairo::ffi::cairo_ft_font_face_create_for_ft_face(
                native.raw_mut() as cairo::freetype::ffi::FT_Face as *mut _,
                0,
            ))
        };
        face.status().context(super::CairoSnafu)?;
        face.set_user_data(&FONT_BYTES, Rc::new(native.clone()))
            .context(super::CairoSnafu)?;
        let version = cairo::Version::new();
        Ok(Self {
            scaled_fonts: RefCell::new(LruCache::new(NonZeroUsize::new(8).unwrap())),
            design_font: OnceCell::new(),
            masks: OnceCell::new(),
            face,
            native,
            outline_fast_path: version.major() == 1
                && version.minor() == 18
                && version.micro() >= 4,
            _library: library,
        })
    }
    /// Rasterize exact glyph positions, preserving the source font and IDs.
    /// Size/positions are physical pixels; color is straight sRGB RGBA.
    /// Empty/whitespace-only runs return None. Output is limited to 64 MiB.
    pub fn raster(
        &self,
        glyphs: &[Glyph],
        size: f64,
        hint: bool,
        color: [f32; 4],
    ) -> Result<Option<Bitmap>> {
        self.raster_transformed(glyphs, size, hint, color, [1., 0., 0., 1., 0., 0.], [0.; 2])
    }
    /// Apply an affine transform to each glyph outline independently of its
    /// baseline position. Translation terms are physical pixels. This supports
    /// synthetic skew without shearing line spacing or glyph placement.
    /// `embolden` is the synthetic-bold expansion in physical pixels along
    /// each axis; positive values rasterize the run as centered multiple
    /// strikes, widening stems like outline expansion.
    pub fn raster_transformed(
        &self,
        glyphs: &[Glyph],
        size: f64,
        hint: bool,
        color: [f32; 4],
        matrix: [f64; 6],
        embolden: [f64; 2],
    ) -> Result<Option<Bitmap>> {
        self.raster_if(
            glyphs,
            RasterStyle {
                size,
                hint,
                color,
                matrix,
                embolden,
            },
            |_, _| true,
        )
    }

    /// Rasterize the run only if the caller accepts its measured bitmap bounds.
    /// The callback runs after validation and extent calculation, before the
    /// bitmap allocation or glyph drawing. It receives the eventual origin and size.
    pub fn raster_if(
        &self,
        glyphs: &[Glyph],
        style: RasterStyle,
        include: impl FnOnce([i32; 2], [u32; 2]) -> bool,
    ) -> Result<Option<Bitmap>> {
        self.raster_impl(glyphs, style, include, true)
    }

    fn raster_impl(
        &self,
        glyphs: &[Glyph],
        style: RasterStyle,
        include: impl FnOnce([i32; 2], [u32; 2]) -> bool,
        use_outline: bool,
    ) -> Result<Option<Bitmap>> {
        let RasterStyle {
            size,
            hint,
            color,
            matrix,
            embolden,
        } = style;
        let [a, b, c, d, _, _] = matrix;
        if !matrix.iter().all(|v| v.is_finite())
            || (a * d - b * c).abs() < 1e-12
            || !embolden
                .iter()
                .all(|v| v.is_finite() && *v >= 0. && *v < size)
        {
            return Err(Error::InvalidRequest);
        }
        if !size.is_finite()
            || size <= 0.
            || size > 4096.
            || glyphs.len() > 100_000
            || color
                .iter()
                .any(|c| !c.is_finite() || !(0. ..=1.).contains(c))
            || glyphs.iter().any(|g| {
                !g.x.is_finite()
                    || !g.y.is_finite()
                    || g.x.abs() > 1e7
                    || g.y.abs() > 1e7
                    || u64::from(g.id) >= self.native.num_glyphs() as u64
            })
        {
            return Err(Error::InvalidRequest);
        }
        if glyphs.is_empty() {
            return Ok(None);
        }
        let glyphs: Vec<_> = glyphs
            .iter()
            .map(|g| cairo::Glyph::new(g.id.into(), g.x, g.y))
            .collect();
        let scaled_font = self.scaled_font(size, hint, matrix)?;
        let outline_eligible = use_outline
            && self.outline_fast_path
            && size >= 1.
            && hint
            && matrix == [1., 0., 0., 1., 0., 0.]
            && embolden == [0., 0.]
            && !self.native.has_color();
        let design = if outline_eligible && let [glyph] = glyphs.as_slice() {
            self.design_extents(glyph, size)
        } else {
            None
        };
        let [bearing_x, bearing_y, ink_width, ink_height] = if let Some(metrics) = design {
            metrics
        } else {
            let extents = scaled_font.glyph_extents(&glyphs);
            scaled_font.status().context(super::CairoSnafu)?;
            [
                extents.x_bearing(),
                extents.y_bearing(),
                extents.width(),
                extents.height(),
            ]
        };
        if ink_width <= 0. || ink_height <= 0. {
            return Ok(None);
        }
        let left = glyphs[0].x() + bearing_x;
        let top = glyphs[0].y() + bearing_y;
        let x = left.floor() - embolden[0] - 1.;
        let y = top.floor() - embolden[1] - 1.;
        let w = (left + ink_width).ceil() + embolden[0] + 1. - x;
        let h = (top + ink_height).ceil() + embolden[1] + 1. - y;
        if w > 16384. || h > 16384. || w * h * 4. > 64. * 1024. * 1024. {
            return Err(Error::InvalidRequest);
        }
        let origin = [x as i32, y as i32];
        let dimensions = [w as u32, h as u32];
        if !include(origin, dimensions) {
            return Ok(None);
        }
        let mut surface =
            ImageSurface::create(Format::ARgb32, w as i32, h as i32).context(super::CairoSnafu)?;
        {
            let context = Context::new(&surface).context(super::CairoSnafu)?;
            context.set_source_rgba(
                color[0] as f64,
                color[1] as f64,
                color[2] as f64,
                color[3] as f64,
            );
            let mask = if outline_eligible
                && let [glyph] = glyphs.as_slice()
                && outline::supported(&scaled_font, glyph, origin, dimensions)
            {
                self.masks.get_or_init(RefCell::default).borrow_mut().get(
                    &scaled_font,
                    size,
                    glyph,
                    origin,
                    dimensions,
                )
            } else if outline_eligible && glyphs.len() > 1 {
                self.masks
                    .get_or_init(RefCell::default)
                    .borrow_mut()
                    .run_mask(&scaled_font, &glyphs, origin, dimensions)
            } else {
                None
            };
            if let Some(mask) = mask {
                context
                    .mask_surface(&mask, 0., 0.)
                    .context(super::CairoSnafu)?;
            } else {
                context.set_scaled_font(&scaled_font);
                context.translate(-x, -y);
                if embolden == [0., 0.] {
                    context.show_glyphs(&glyphs).context(super::CairoSnafu)?;
                } else {
                    // Centered strikes: coverage unions into widened stems,
                    // approximating outline expansion for synthetic bold.
                    for (dx, dy) in [
                        (-embolden[0] * 0.5, -embolden[1] * 0.5),
                        (embolden[0] * 0.5, embolden[1] * 0.5),
                    ] {
                        let _ = context.save();
                        context.translate(dx, dy);
                        context.show_glyphs(&glyphs).context(super::CairoSnafu)?;
                        let _ = context.restore();
                    }
                }
            }
        }
        surface.flush();
        let stride = surface.stride() as usize;
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        {
            let data = surface.data().context(super::PixelsSnafu)?;
            for row in data.chunks_exact(stride).take(h as usize) {
                for pixel in row[..w as usize * 4].as_chunks::<4>().0 {
                    let p = u32::from_ne_bytes(*pixel);
                    rgba.extend_from_slice(&[
                        (p >> 16) as u8,
                        (p >> 8) as u8,
                        p as u8,
                        (p >> 24) as u8,
                    ]);
                }
            }
        }
        Ok(Some(Bitmap {
            origin,
            size: dimensions,
            rgba,
        }))
    }

    fn design_extents(&self, glyph: &cairo::Glyph, size: f64) -> Option<[f64; 4]> {
        let em = u16::try_from(self.native.em_size()).ok()?;
        if em == 0 || self.native.has_fixed_sizes() || !self.native.is_scalable() {
            return None;
        }
        let units = f64::from(em);
        // Cairo measures unhinted metrics at the design size, after loading
        // once at the requested size to determine the glyph format. Ordinary
        // outline faces can measure directly in the design font instead.
        let font = self
            .design_font
            .get_or_init(|| {
                self.new_scaled_font(
                    Matrix::new(units, 0., 0., units, 0., 0.),
                    true,
                    HintMetrics::On,
                )
                .ok()
            })
            .as_ref()?;
        let ink = font.glyph_extents(&[cairo::Glyph::new(glyph.index(), 0., 0.)]);
        font.status().ok()?;
        let metrics = [ink.x_bearing(), ink.y_bearing(), ink.width(), ink.height()]
            .map(|value| (value / units) * size);
        let left = glyph.x() + metrics[0];
        let top = glyph.y() + metrics[1];
        let bounds = [left, top, left + metrics[2], top + metrics[3]];
        if !em.is_power_of_two()
            && bounds
                .into_iter()
                .any(|value| (value - value.round()).abs() < 1e-8)
        {
            return None;
        }
        Some(metrics)
    }

    fn scaled_font(
        &self,
        size: f64,
        hint: bool,
        [a, b, c, d, e, f]: [f64; 6],
    ) -> Result<ScaledFont> {
        // Keep a few exact matrices per immutable FreeType face, following
        // MyGO's scaledFont cache. Extents and drawing use the same font.
        let values = [a * size, b * size, c * size, d * size, e, f];
        let key = (values.map(f64::to_bits), hint);
        let mut cache = self.scaled_fonts.borrow_mut();
        if let Some(font) = cache.get(&key) {
            return Ok(font.clone());
        }
        let [a, b, c, d, e, f] = values;
        let font = self.new_scaled_font(Matrix::new(a, b, c, d, e, f), hint, HintMetrics::Off)?;
        cache.put(key, font.clone());
        Ok(font)
    }

    fn new_scaled_font(
        &self,
        matrix: Matrix,
        hint: bool,
        metrics: HintMetrics,
    ) -> Result<ScaledFont> {
        let mut options = FontOptions::new().context(super::CairoSnafu)?;
        options.set_antialias(Antialias::Gray);
        options.set_hint_metrics(metrics);
        options.set_hint_style(if hint {
            HintStyle::Medium
        } else {
            HintStyle::None
        });
        ScaledFont::new(&self.face, &matrix, &Matrix::identity(), &options)
            .context(super::CairoSnafu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires Fontconfig and a system sans-serif font"]
    fn in_memory_face_keeps_positions_and_premultiplied_pixels() {
        let path = std::process::Command::new("fc-match")
            .args(["-f", "%{file}", "sans-serif"])
            .output()
            .unwrap();
        assert!(path.status.success());
        let path = std::str::from_utf8(&path.stdout).unwrap();
        let font = Font::from_bytes(std::fs::read(path).unwrap(), 0).unwrap();
        let id = font.native.get_char_index('A' as usize).unwrap();
        let a = font
            .raster(&[Glyph { id, x: 0., y: 20. }], 18., true, [1., 0., 0., 0.5])
            .unwrap()
            .unwrap();
        let b = font
            .raster(
                &[Glyph { id, x: 30., y: 40. }],
                18.,
                true,
                [1., 0., 0., 0.5],
            )
            .unwrap()
            .unwrap();
        assert_eq!(a.size, b.size);
        assert_eq!(a.rgba, b.rgba);
        assert_eq!([a.origin[0] + 30, a.origin[1] + 20], b.origin);
        assert!(a.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 80));
        for pixel in a.rgba.as_chunks::<4>().0 {
            assert_eq!(pixel[0], pixel[3]);
            assert_eq!(pixel[1], 0);
            assert_eq!(pixel[2], 0);
            assert!(pixel[3] <= 128);
        }
        assert!(
            font.raster(
                &[Glyph {
                    id: u32::MAX,
                    x: 0.,
                    y: 0.
                }],
                18.,
                true,
                [1.; 4]
            )
            .is_err()
        );
        assert!(font.raster(&[], 18., true, [1.; 4]).unwrap().is_none());
        assert!(Font::from_bytes(vec![0; 32], 0).is_err());
    }
    #[test]
    #[ignore = "requires Fontconfig and a variable font with a weight axis"]
    fn variable_instances_are_distinct_and_cannot_mutate_cached_faces() {
        let files = std::process::Command::new("fc-list")
            .args([":variable=true", "-f", "%{file}\n"])
            .output()
            .unwrap();
        assert!(files.status.success());
        let paths = std::str::from_utf8(&files.stdout).unwrap();
        let path = paths.lines().next().expect("no variable font installed");
        let bytes: Rc<dyn AsRef<[u8]>> = Rc::new(std::fs::read(path).unwrap());
        let base = Font::from_shared(bytes.clone(), 0).unwrap();
        let mut info = std::ptr::null_mut();
        // SAFETY: valid retained FT_Face; FreeType initializes the allocated
        // descriptor, which is freed after copying the bounded axis metadata.
        assert_eq!(
            unsafe {
                cairo::freetype::ffi::FT_Get_MM_Var(
                    base.native.raw() as *const _ as cairo::freetype::ffi::FT_Face,
                    &mut info,
                )
            },
            0
        );
        let (count, weight) = unsafe {
            let count = (*info).num_axis as usize;
            assert!(count > 0 && count <= 64);
            let axes = std::slice::from_raw_parts((*info).axis, count);
            (
                count,
                axes.iter()
                    .position(|a| a.tag as u32 == u32::from_be_bytes(*b"wght"))
                    .expect("variable font has no weight axis"),
            )
        };
        // SAFETY: descriptor belongs to this face's live library, and is no
        // longer accessed after this call.
        unsafe {
            cairo::freetype::ffi::FT_Done_MM_Var(base._library.raw(), info);
        }
        let mut low = vec![0; count];
        low[weight] = -16384;
        let mut high = vec![0; count];
        high[weight] = 16384;
        let thin = Font::from_shared_variations(bytes.clone(), 0, &low).unwrap();
        let heavy = Font::from_shared_variations(bytes.clone(), 0, &high).unwrap();
        let id = base.native.get_char_index('S' as usize).unwrap();
        let glyphs = [Glyph { id, x: 2., y: 40. }];
        let a = thin
            .raster(&glyphs, 36., false, [0., 0., 0., 1.])
            .unwrap()
            .unwrap();
        let b = heavy
            .raster(&glyphs, 36., false, [0., 0., 0., 1.])
            .unwrap()
            .unwrap();
        let mass = |b: &Bitmap| {
            b.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| p[3] as u64)
                .sum::<u64>()
        };
        assert!(
            mass(&b) > mass(&a) * 12 / 10,
            "normalized weight was ignored"
        );
        let again = thin
            .raster(&glyphs, 36., false, [0., 0., 0., 1.])
            .unwrap()
            .unwrap();
        assert_eq!(a.origin, again.origin);
        assert_eq!(a.rgba, again.rgba);
        assert!(Font::from_shared_variations(bytes, 0, &[i16::MAX]).is_err());
    }
    #[test]
    #[ignore = "requires Fontconfig and a system sans-serif font"]
    fn outline_transform_matches_individually_transformed_glyphs() {
        let path = std::process::Command::new("fc-match")
            .args(["-f", "%{file}", "sans-serif"])
            .output()
            .unwrap();
        assert!(path.status.success());
        let font = Font::from_bytes(
            std::fs::read(std::str::from_utf8(&path.stdout).unwrap()).unwrap(),
            0,
        )
        .unwrap();
        let id = font.native.get_char_index('A' as usize).unwrap();
        let glyphs = [Glyph { id, x: 20., y: 40. }, Glyph { id, x: 65., y: 65. }];
        let matrix = [1., 0., 0.25, 1., 2., -3.];
        let bitmap = font
            .raster_transformed(&glyphs, 24., false, [1.; 4], matrix, [0.; 2])
            .unwrap()
            .unwrap();
        let mut surface = ImageSurface::create(Format::ARgb32, 128, 96).unwrap();
        {
            let context = Context::new(&surface).unwrap();
            let mut options = FontOptions::new().unwrap();
            options.set_antialias(Antialias::Gray);
            options.set_hint_metrics(HintMetrics::Off);
            options.set_hint_style(HintStyle::None);
            context.set_font_options(&options);
            context.set_font_face(&font.face);
            context.set_font_size(24.);
            context.set_source_rgba(1., 1., 1., 1.);
            for glyph in glyphs {
                context.save().unwrap();
                context.translate(glyph.x, glyph.y);
                context.transform(Matrix::new(
                    matrix[0], matrix[1], matrix[2], matrix[3], matrix[4], matrix[5],
                ));
                context
                    .show_glyphs(&[cairo::Glyph::new(glyph.id.into(), 0., 0.)])
                    .unwrap();
                context.restore().unwrap();
            }
        }
        surface.flush();
        let stride = surface.stride() as usize;
        let data = surface.data().unwrap();
        for y in 0..96 {
            for x in 0..128 {
                let expected = (u32::from_ne_bytes(
                    data[y * stride + x * 4..y * stride + x * 4 + 4]
                        .try_into()
                        .unwrap(),
                ) >> 24) as u8;
                let bx = x as i32 - bitmap.origin[0];
                let by = y as i32 - bitmap.origin[1];
                let actual = if bx >= 0
                    && by >= 0
                    && bx < bitmap.size[0] as i32
                    && by < bitmap.size[1] as i32
                {
                    bitmap.rgba[(by as usize * bitmap.size[0] as usize + bx as usize) * 4 + 3]
                } else {
                    0
                };
                assert!(
                    actual.abs_diff(expected) <= 1,
                    "at {x},{y}: {actual}/{expected}"
                );
            }
        }
        assert!(
            font.raster_transformed(&glyphs, 24., false, [1.; 4], [0.; 6], [0.; 2])
                .is_err()
        );
    }
}
