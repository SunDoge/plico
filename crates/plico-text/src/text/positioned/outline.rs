//! Rasterize ordinary outlines without reloading it for Cairo compositing.

use cairo::{Context, Format, Glyph, ImageSurface, ScaledFont, freetype::ffi as ft};
use plico_cache::ByteLru;
use std::sync::OnceLock;

const MAX_CACHED_BYTES: usize = 256 * 1024;
const MAX_CACHED_MASKS: usize = 256;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct Placement {
    offset: [i32; 2],
    phase: [i32; 2],
}

impl Placement {
    fn new(glyph: &Glyph, origin: [i32; 2]) -> Option<Self> {
        let base = [glyph.x().floor(), glyph.y().floor()];
        let quarter = [(glyph.x() - base[0]) * 4., (glyph.y() - base[1]) * 4.];
        // Cairo rounds the glyph origin to the nearest quarter pixel.
        if quarter
            .iter()
            .any(|phase| (phase.fract() - 0.5).abs() <= 1. / 64.)
        {
            return None;
        }
        Some(Self {
            offset: [
                (base[0] as i32).checked_sub(origin[0])?,
                (base[1] as i32).checked_sub(origin[1])?,
            ],
            phase: quarter.map(|value| (value.round() * 16.) as i32),
        })
    }
}

#[derive(Hash, PartialEq, Eq)]
struct MaskKey {
    glyph: u32,
    size: u64,
    placement: Placement,
    dimensions: [u32; 2],
}

pub(super) struct Masks {
    entries: ByteLru<MaskKey, ImageSurface>,
    // Only a routing hint. A collision can never return another glyph's pixels.
    recent: [u32; 256],
}

impl Default for Masks {
    fn default() -> Self {
        Self {
            entries: ByteLru::new(MAX_CACHED_MASKS),
            recent: [u32::MAX; 256],
        }
    }
}

impl Masks {
    // Like MyGO's mask atlas, retain the shape independently of its paint.
    // This cache belongs to one fixed face and only accepts ordinary hinted outlines.
    pub(super) fn get(
        &mut self,
        font: &ScaledFont,
        size: f64,
        glyph: &Glyph,
        origin: [i32; 2],
        dimensions: [u32; 2],
    ) -> Option<ImageSurface> {
        let key = MaskKey {
            glyph: glyph.index().try_into().ok()?,
            size: size.to_bits(),
            placement: Placement::new(glyph, origin)?,
            dimensions,
        };
        if let Some(mask) = self.entries.get(&key) {
            return Some(mask.clone());
        }
        let mask = mask(font, key.glyph, key.placement, dimensions)?;
        let bytes = mask_bytes(&mask);
        self.entries.put(key, mask.clone(), bytes, MAX_CACHED_BYTES);
        Some(mask)
    }
}

fn mask_bytes(mask: &ImageSurface) -> usize {
    mask.stride() as usize * mask.height() as usize
}

pub(super) fn supported(
    font: &ScaledFont,
    glyph: &Glyph,
    origin: [i32; 2],
    dimensions: [u32; 2],
) -> bool {
    static QUARTER_PHASES: OnceLock<bool> = OnceLock::new();
    if dimensions[0].max(dimensions[1]) > 512 {
        return false;
    }
    // Cairo can be built with a legacy compositor even at the same version.
    if let Some(supported) = QUARTER_PHASES.get() {
        return *supported;
    }
    probe(font, glyph, origin, dimensions)
        .is_some_and(|supported| *QUARTER_PHASES.get_or_init(|| supported))
}

fn probe(
    font: &ScaledFont,
    glyph: &Glyph,
    [x, y]: [i32; 2],
    [width, height]: [u32; 2],
) -> Option<bool> {
    let origin = [x - 2, y - 2];
    let dimensions = [width + 4, height + 4];
    let glyph = Glyph::new(
        glyph.index(),
        glyph.x().floor() + 0.25,
        glyph.y().floor() + 0.25,
    );
    let mut direct = mask(
        font,
        glyph.index().try_into().ok()?,
        Placement::new(&glyph, origin)?,
        dimensions,
    )?;
    let mut reference =
        ImageSurface::create(Format::ARgb32, dimensions[0] as i32, dimensions[1] as i32).ok()?;
    {
        let context = Context::new(&reference).ok()?;
        context.set_source_rgba(1., 1., 1., 1.);
        context.set_scaled_font(font);
        context.translate(-f64::from(origin[0]), -f64::from(origin[1]));
        context.show_glyphs(&[glyph]).ok()?;
    }
    let direct_stride = direct.stride() as usize;
    let reference_stride = reference.stride() as usize;
    let direct = direct.data().ok()?;
    let reference = reference.data().ok()?;
    let mut has_ink = false;
    for (alpha, rgba) in direct
        .chunks_exact(direct_stride)
        .zip(reference.chunks_exact(reference_stride))
    {
        for (&mask, pixel) in alpha.iter().zip(rgba.as_chunks::<4>().0) {
            if mask != (u32::from_ne_bytes(*pixel) >> 24) as u8 {
                return Some(false);
            }
            has_ink |= mask != 0;
        }
    }
    has_ink.then_some(true)
}

struct LockedFace<'a>(&'a ScaledFont);

impl Drop for LockedFace<'_> {
    fn drop(&mut self) {
        // SAFETY: created only after locking this scaled font successfully.
        unsafe { cairo::ffi::cairo_ft_scaled_font_unlock_face(self.0.to_raw_none()) };
    }
}

fn mask(
    font: &ScaledFont,
    glyph: u32,
    placement: Placement,
    [width, height]: [u32; 2],
) -> Option<ImageSurface> {
    let stride = Format::A8.stride_for_width(width).ok()?;
    let mut data = vec![0; stride as usize * height as usize];
    write_mask(
        font,
        glyph,
        placement,
        [width, height],
        stride as usize,
        &mut data,
    )?;
    ImageSurface::create_for_data(data, Format::A8, width as i32, height as i32, stride).ok()
}

impl Masks {
    // Terminal text is batched into runs. Keep one A8 surface for the run,
    // preserving Cairo's quarter-pixel placement for each glyph.
    pub(super) fn run_mask(
        &mut self,
        font: &ScaledFont,
        glyphs: &[Glyph],
        origin: [i32; 2],
        [width, height]: [u32; 2],
    ) -> Option<ImageSurface> {
        if !(2..=128).contains(&glyphs.len()) || width.max(height) > 512 {
            return None;
        }
        // Cairo already caches hot glyphs. Bypass its extra outline loads
        // only on cold runs, not on changing combinations of the same digits.
        let mut cold = 0;
        for glyph in glyphs {
            let id = glyph.index() as u32;
            let index = id as usize % self.recent.len();
            let slot = &mut self.recent[index];
            cold += usize::from(*slot != id);
            *slot = id;
        }
        if cold * 2 < glyphs.len() || !supported(font, &glyphs[0], origin, [width, height]) {
            return None;
        }
        let stride = Format::A8.stride_for_width(width).ok()?;
        let mut data = vec![0; stride as usize * height as usize];
        for glyph in glyphs {
            write_mask(
                font,
                glyph.index().try_into().ok()?,
                Placement::new(glyph, origin)?,
                [width, height],
                stride as usize,
                &mut data,
            )?;
        }
        ImageSurface::create_for_data(data, Format::A8, width as i32, height as i32, stride).ok()
    }
}
fn write_mask(
    font: &ScaledFont,
    glyph: u32,
    placement: Placement,
    [width, height]: [u32; 2],
    stride: usize,
    data: &mut [u8],
) -> Option<()> {
    // SAFETY: this scaled font is backed by FreeType and stays alive until
    // unlocking. The raw face and slot never escape the lock scope.
    let face = unsafe { cairo::ffi::cairo_ft_scaled_font_lock_face(font.to_raw_none()) };
    if face.is_null() {
        return None;
    }
    let lock = LockedFace(font);
    let face = face.cast::<ft::FT_FaceRec>();
    // SAFETY: Cairo has configured the size on the exclusively locked face.
    // FreeType owns the slot and its bitmap until the next load or unlock.
    let (slot, bitmap) = unsafe {
        if ft::FT_Load_Glyph(face, glyph, ft::FT_LOAD_IGNORE_TRANSFORM) != 0 {
            return None;
        }
        let slot = (*face).glyph;
        if slot.is_null() || (*slot).format != ft::FT_GLYPH_FORMAT_OUTLINE {
            return None;
        }
        let [dx, dy] = placement.phase;
        ft::FT_Outline_Translate(&raw const (*slot).outline, dx as _, -dy as _);
        if ft::FT_Render_Glyph(slot, ft::FT_RENDER_MODE_NORMAL) != 0 {
            return None;
        }
        (&*slot, &(*slot).bitmap)
    };
    if u32::from(bitmap.pixel_mode as u8) != ft::FT_PIXEL_MODE_GRAY || bitmap.num_grays != 256 {
        return None;
    }
    let left = placement.offset[0].checked_add(slot.bitmap_left)?;
    let top = placement.offset[1].checked_sub(slot.bitmap_top)?;
    let [left, top] = [usize::try_from(left).ok()?, usize::try_from(top).ok()?];
    let [columns, rows] = [bitmap.width as usize, bitmap.rows as usize];
    let pitch = usize::try_from(bitmap.pitch).ok()?;
    if bitmap.buffer.is_null()
        || columns > pitch
        || left.checked_add(columns)? > width as usize
        || top.checked_add(rows)? > height as usize
    {
        return None;
    }
    // SAFETY: FreeType supplies `rows` live rows of `pitch` bytes for this
    // positive-pitch grayscale slot. The slice is consumed before unlock.
    let bytes = isize::try_from(pitch.checked_mul(rows)?).ok()? as usize;
    let source = unsafe { std::slice::from_raw_parts(bitmap.buffer, bytes) };
    for row in 0..rows {
        let offset = (top + row) * stride + left;
        let dest = &mut data[offset..offset + columns];
        // Let Cairo handle overlapping outlines and their coverage operator.
        if dest.iter().any(|&v| v != 0) {
            return None;
        }
        dest.copy_from_slice(&source[row * pitch..][..columns]);
    }
    drop(lock);
    Some(())
}
