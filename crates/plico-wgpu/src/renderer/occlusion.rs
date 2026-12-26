//! Reverse painter-order culling and CPU-side scissors for large fills and images.
//! Draw the original instance in disjoint pieces so interpolation, coverage
//! and blending are unchanged. Float bounds are physical [left, top, right,
//! bottom]. Integer scissors are target-relative [x, y, width, height].
use super::ring::{intersect_scissor, outside_core, target_scissor};
use super::{DrawSource, Quad};

pub(super) const MIN_COVER_AREA: f32 = 64. * 64.;
const MAX_PIECES: usize = 12;
const MAX_PASS_PIECES: usize = 32;
// Failed splits also cost CPU. Bound attempts independently of the output
// budget so a stream of overlapping, highly fragmented panels stays cheap.
const MAX_SPLIT_ATTEMPTS: usize = 64;
const MIN_AREA: u32 = 256 * 256;
// A small center cutout can cost four hardware draws. Charge for the
// scissor changes as well as the fraction of the original area saved.
const MIN_SAVED_PER_PIECE: u64 = 128 * 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Span {
    start: u8,
    end: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Visibility {
    #[default]
    Visible,
    Candidate,
    Culled,
    Clipped(Span),
}

#[derive(Clone, Copy, Default)]
struct Cover {
    bounds: [f32; 4],
    area: f32,
}

impl Cover {
    fn new(bounds: [f32; 4]) -> Self {
        let [l, t, r, b] = bounds;
        Self {
            bounds,
            area: (r - l) * (b - t),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct DrawInfo {
    visible: Option<[f32; 4]>,
    opaque: Option<[f32; 4]>,
    barrier: bool,
    visibility: Visibility,
}

/// One reusable plan per render target depth. Only useful splits allocate scissors.
#[derive(Default)]
pub(super) struct Plan {
    draws: Vec<DrawInfo>,
    opacity: Vec<(u64, bool)>,
    scanned_bytes: usize,
    areas: Vec<[u32; 4]>,
    pub(super) saved_pixels: u64,
}

fn pixels(area: [u32; 4]) -> u64 {
    u64::from(area[2]) * u64::from(area[3])
}

impl Plan {
    pub(super) fn clear(&mut self) {
        self.draws.clear();
        self.scanned_bytes = 0;
        self.areas.clear();
        self.saved_pixels = 0;
    }

    pub(super) fn visibility(&self, index: usize) -> Visibility {
        self.draws
            .get(index)
            .map_or(Visibility::Visible, |info| info.visibility)
    }

    pub(super) fn scissors(&self, span: Span) -> &[[u32; 4]] {
        &self.areas[span.start as usize..span.end as usize]
    }

    // Only scan substantial, immutable RGBA pictures. Keep the metadata bounded
    // independently of texture residency and never hold a pixel buffer alive.
    fn image_cover(&mut self, image: &crate::image::ImageQuad, masked: bool) -> Option<[f32; 4]> {
        let mut q = image.quad;
        if masked
            || q.rect[2] * q.rect[3] < MIN_AREA as f32
            || image.alpha != 1.
            || image.tint.is_some()
            || image.uv_transform.is_some()
            || image.image.format != peniko::ImageFormat::Rgba8
            || image.image.data.len() as u64
                != (u64::from(image.image.width) * u64::from(image.image.height)).saturating_mul(4)
            || image.image.data.is_empty()
        {
            return None;
        }
        q.colors = [[1.; 4]; 2];
        let core = opaque_core(&q, false)?;
        let id = image.image.data.id();
        let opaque = if let Some((_, opaque)) = self.opacity.iter().find(|(key, _)| *key == id) {
            *opaque
        } else {
            // A sequence of distinct streaming images must not trigger an unbounded scan.
            let bytes = self.scanned_bytes.checked_add(image.image.data.len())?;
            if bytes > 32 * 1024 * 1024 {
                return None;
            }
            self.scanned_bytes = bytes;
            let opaque = image
                .image
                .data
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255);
            if self.opacity.len() == 16 {
                self.opacity.remove(0);
            }
            self.opacity.push((id, opaque));
            opaque
        };
        opaque.then_some(core)
    }

    #[cfg(test)]
    fn build(
        &mut self,
        items: DrawSource<'_>,
        background_count: usize,
        target: Option<[u32; 4]>,
    ) -> u64 {
        self.build_regions(items, background_count, target, None)
    }
    pub(super) fn build_regions(
        &mut self,
        items: DrawSource<'_>,
        background_count: usize,
        target: Option<[u32; 4]>,
        regions: Option<&[[u32; 4]]>,
    ) -> u64 {
        self.clear();

        // MyGO skips the bounds pass when there is no opaque fill. Also skip
        // draws after the last cover: none of those can be occluded.
        let mut mask = None;
        let mut last_cover = 0;
        for (index, draw) in items.iter().enumerate() {
            match draw {
                crate::Draw::SetMask(value) => mask = Some(value.rect),
                crate::Draw::SetCoverage(value) => mask = Some(value.rect),
                crate::Draw::ResetMask => mask = None,
                crate::Draw::Image(image)
                    if index > background_count
                        && target.is_some()
                        && self.image_cover(image, mask.is_some()).is_some() =>
                {
                    last_cover = index;
                }
                crate::Draw::Quad(value) if opaque_core(value, mask.is_some()).is_some() => {
                    last_cover = index;
                }
                _ => {}
            }
        }
        // A cover at the start has no earlier draw to hide.
        if last_cover <= background_count {
            return 0;
        }

        mask = None;
        for draw in items.iter().take(last_cover + 1) {
            let mut info = draw_info(draw, mask, target.is_some());
            if target.is_some()
                && let crate::Draw::Image(image) = draw
            {
                info.opaque = self.image_cover(image, mask.is_some());
            }
            self.draws.push(info);
            match draw {
                crate::Draw::SetMask(value) => mask = Some(value.rect),
                crate::Draw::SetCoverage(value) => mask = Some(value.rect),
                crate::Draw::ResetMask => mask = None,
                _ => {}
            }
        }
        self.mark_occluded(background_count, target, regions)
    }

    fn mark_occluded(
        &mut self,
        background_count: usize,
        target: Option<[u32; 4]>,
        regions: Option<&[[u32; 4]]>,
    ) -> u64 {
        // Keep only the eight largest later covers, bounding the reverse pass just
        // as MyGO does. Backdrop readers are painter-order barriers.
        let mut covers = [Cover::default(); 8];
        let mut attempts = 0;
        let mut count = 0usize;
        let mut culled = 0u64;
        for info in self.draws[background_count..].iter_mut().rev() {
            if info.barrier {
                count = 0;
                continue;
            }
            if count > 0
                && let Some(visible) = info.visible
            {
                let later = &covers[..count];
                if later.iter().any(|cover| contains(cover.bounds, visible)) {
                    info.visibility = Visibility::Culled;
                } else if info.visibility == Visibility::Candidate
                    && attempts < MAX_SPLIT_ATTEMPTS
                    && let Some(target) = target
                {
                    attempts += 1;
                    info.visibility = split_regions(
                        &mut self.areas,
                        &mut self.saved_pixels,
                        visible,
                        target,
                        later,
                        regions,
                    );
                }
                if info.visibility == Visibility::Culled {
                    culled += 1;
                    continue;
                }
            }
            let Some(cover) = info.opaque else { continue };
            let cover = Cover::new(cover);
            if count < covers.len() {
                covers[count] = cover;
                count += 1;
            } else {
                let smallest = covers
                    .iter_mut()
                    .min_by(|a, b| a.area.total_cmp(&b.area))
                    .unwrap();
                if cover.area > smallest.area {
                    *smallest = cover;
                }
            }
        }
        culled
    }
}

// Seed the bounded split with the dirty regions themselves. Nested render
// targets and atlas tiles also have independent viewport origins.
pub(super) fn replay_target(
    depth: usize,
    origin: [f32; 2],
    size: [u32; 2],
    regions: Option<&[[u32; 4]]>,
) -> Option<[u32; 4]> {
    if depth != 0 || origin != [0.; 2] {
        return None;
    }
    let area = match regions {
        None => [0, 0, size[0], size[1]],
        Some(areas)
            if (2..=4).contains(&areas.len())
                && areas.iter().any(|&a| pixels(a) >= u64::from(MIN_AREA)) =>
        {
            [0, 0, size[0], size[1]]
        }
        Some([area]) => intersect_scissor(*area, [0, 0, size[0], size[1]])?,
        _ => return None,
    };
    (area[2].saturating_mul(area[3]) >= MIN_AREA).then_some(area)
}

pub(super) fn rect(rect: [f32; 4], inset: f32) -> Option<[f32; 4]> {
    let [x, y, width, height] = rect;
    let out = [x + inset, y + inset, x + width - inset, y + height - inset];
    (rect.iter().all(|value| value.is_finite())
        && out.iter().all(|value| value.is_finite())
        && out[2] > out[0]
        && out[3] > out[1])
        .then_some(out)
}

pub(super) fn intersect(a: [f32; 4], b: [f32; 4]) -> Option<[f32; 4]> {
    let out = [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ];
    (out[2] > out[0] && out[3] > out[1]).then_some(out)
}

fn clipped(
    mut bounds: [f32; 4],
    clip: Option<[f32; 4]>,
    mask: Option<[f32; 4]>,
) -> Option<[f32; 4]> {
    if let Some(clip) = clip {
        bounds = intersect(bounds, rect(clip, -1.)?)?;
    }
    if let Some(mask) = mask {
        bounds = intersect(bounds, rect(mask, -1.)?)?;
    }
    Some(bounds)
}

fn quad_visible(quad: &Quad, mask: Option<[f32; 4]>) -> Option<[f32; 4]> {
    // Rotating the shader's one-pixel fringe can project more than a pixel
    // onto a screen axis.
    let fringe = if matches!(quad.geometry, crate::QuadGeometry::Rotated(_)) {
        2.
    } else {
        1.
    };
    clipped(rect(quad.rect, -fringe)?, quad.clip, mask)
}

fn plain_surface(quad: &Quad) -> bool {
    quad.geometry == crate::QuadGeometry::AxisAligned
        && !quad.material
        && quad.shadow_hole.is_none()
        && quad.shadow_sigma == 0.
        && quad.border_width == 0.
}

/// The rectangle whose covered pixel samples are certainly opaque. One pixel
/// of slack excludes the quad's antialiased edge and any fractional clip edge.
fn opaque_core(quad: &Quad, masked: bool) -> Option<[f32; 4]> {
    // As in Rune, reserve occlusion planning for substantial covers. Test
    // the cheap upper bound before computing the inset and clipped core.
    if quad.rect[2] * quad.rect[3] < MIN_COVER_AREA
        || masked
        || !plain_surface(quad)
        || quad.clip_radii != [0.; 4]
        || quad.colors[0][3] != 1.
        || quad.colors[1][3] != 1.
    {
        return None;
    }
    // Like MyGO's occluderOf/shadowCore, inset beyond the entire corner
    // before claiming opaque pixels. Plico's continuous contour reaches
    // 1.528665 radii along a straight side.
    let radius = quad.radii.into_iter().fold(0., f32::max);
    let half_short_side = quad.rect[2].min(quad.rect[3]) * 0.5;
    let radius = radius.min(half_short_side);
    let extent = if quad.shadow_smoothing > 0. && radius < half_short_side {
        radius * 1.528665
    } else {
        radius
    };
    let mut core = rect(quad.rect, extent + 1.)?;
    if let Some(clip) = quad.clip {
        core = intersect(core, rect(clip, 1.)?)?;
    }
    Some(core)
}

fn draw_info(draw: crate::Draw<'_>, mask: Option<[f32; 4]>, partial: bool) -> DrawInfo {
    let quad = |quad: &Quad| quad_visible(quad, mask);
    let visibility = |q: &Quad| {
        if partial && mask.is_none() && q.rect[2] * q.rect[3] >= MIN_AREA as f32 && plain_surface(q)
        {
            Visibility::Candidate
        } else {
            Visibility::Visible
        }
    };
    match draw {
        crate::Draw::Quad(value) => DrawInfo {
            visible: quad(value),
            opaque: opaque_core(value, mask.is_some()),
            visibility: visibility(value),
            ..Default::default()
        },
        crate::Draw::Erase(value) => DrawInfo {
            visible: quad(value),
            ..Default::default()
        },
        crate::Draw::Image(value) => DrawInfo {
            visible: quad(&value.quad),
            visibility: visibility(&value.quad),
            ..Default::default()
        },
        crate::Draw::PositionedGlyph(crate::image::PositionedGlyph(value)) => DrawInfo {
            visible: quad(&value.quad),
            ..Default::default()
        },
        crate::Draw::CoveragePath(path) => DrawInfo {
            visible: quad(&path.quad),
            ..Default::default()
        },
        crate::Draw::ExternalImage(value) => DrawInfo {
            visible: quad(&value.quad),
            ..Default::default()
        },
        crate::Draw::Layer(value) => DrawInfo {
            visible: if value.scene.occlusion_cullable() {
                quad(&value.quad)
            } else {
                None
            },
            barrier: value.scene.reads_backdrop(),
            ..Default::default()
        },
        // Effects may carry renderer work beyond their output rectangle. MyGO
        // likewise never culls them; backdrop readers additionally stop covers
        // from reaching draws before the read.
        crate::Draw::Effect(effect, _) => DrawInfo {
            barrier: effect.reads_backdrop(),
            ..Default::default()
        },
        crate::Draw::SetMask(_) | crate::Draw::SetCoverage(_) | crate::Draw::ResetMask => {
            DrawInfo::default()
        }
        #[cfg(all(target_os = "linux", feature = "system-text"))]
        crate::Draw::Text(run) => {
            let visible = run.ink_bounds().and_then(|bounds| {
                let bounds = bounds.map(|edge| edge as f32);
                bounds.iter().all(|edge| edge.is_finite()).then_some(bounds)
            });
            DrawInfo {
                visible: visible.and_then(|bounds| clipped(bounds, run.clip, mask)),
                ..Default::default()
            }
        }
    }
}

fn contains(outer: [f32; 4], inner: [f32; 4]) -> bool {
    outer[0] <= inner[0] && outer[1] <= inner[1] && outer[2] >= inner[2] && outer[3] >= inner[3]
}

#[cfg(test)]
fn split(
    areas: &mut Vec<[u32; 4]>,
    saved_pixels: &mut u64,
    visible: [f32; 4],
    target: [u32; 4],
    covers: &[Cover],
) -> Visibility {
    split_regions(areas, saved_pixels, visible, target, covers, None)
}
fn split_regions(
    areas: &mut Vec<[u32; 4]>,
    saved_pixels: &mut u64,
    visible: [f32; 4],
    target: [u32; 4],
    covers: &[Cover],
    regions: Option<&[[u32; 4]]>,
) -> Visibility {
    let start = areas.len();
    if start >= MAX_PASS_PIECES {
        return Visibility::Visible;
    }
    let [x, y, w, h] = target;
    let Some(whole) = target_scissor(visible, [0.; 2], [x + w, y + h])
        .and_then(|bounds| intersect_scissor(bounds, target))
    else {
        return Visibility::Visible;
    };
    let mut pieces = [[0; 4]; MAX_PIECES];
    let mut len = 0;
    for &area in regions.unwrap_or(&[whole]) {
        if let Some(piece) = intersect_scissor(whole, area) {
            pieces[len] = piece;
            len += 1;
        }
    }
    let total: u64 = pieces[..len].iter().copied().map(pixels).sum();
    // The sum is an upper bound even if the cores overlap or lie offscreen.
    if total < u64::from(MIN_AREA) || covers.iter().map(|c| c.area).sum::<f32>() * 4. < total as f32
    {
        return Visibility::Visible;
    }

    let mut saved = 0;
    // Spend the bounded scissor budget on large covers first. Keep a
    // profitable partial solution if another cut would fragment it too far.
    let mut ordered = [Cover::default(); 8];
    let ordered = &mut ordered[..covers.len()];
    ordered.copy_from_slice(covers);
    ordered.sort_unstable_by(|a, b| b.area.total_cmp(&a.area));
    for cover in ordered {
        if len + 3 > MAX_PIECES && saved * 2 >= total {
            break;
        }
        let [left, top, right, bottom] = cover.bounds;
        // Round visible bounds out, but only whole pixels inside the
        // guaranteed opaque core may be subtracted.
        let (l, t) = (left.ceil() as u32, top.ceil() as u32);
        let (r, b) = (right.floor() as u32, bottom.floor() as u32);
        if r <= l || b <= t {
            continue;
        }
        let cover = [l, t, r - l, b - t];
        // Walk backwards so swap-removing and appending strips never
        // revisits a piece from this cover or skips an untested piece.
        for i in (0..len).rev() {
            let Some(core) = intersect_scissor(pieces[i], cover) else {
                continue;
            };
            let strips = outside_core(pieces[i], core);
            let strips = strips.as_slice();
            saved += pixels(core);
            len -= 1;
            pieces[i] = pieces[len];
            let end = len + strips.len();
            let Some(slots) = pieces.get_mut(len..end) else {
                return Visibility::Visible;
            };
            slots.copy_from_slice(strips);
            len = end;
        }
    }
    // Several overlapping cores can collectively cover the entire draw.
    if len == 0 {
        return Visibility::Culled;
    }
    if start + len > MAX_PASS_PIECES
        || saved * 4 < total
        || saved < MIN_SAVED_PER_PIECE * len as u64
    {
        return Visibility::Visible;
    }
    *saved_pixels += saved;
    areas.extend_from_slice(&pieces[..len]);
    Visibility::Clipped(Span {
        start: start as u8,
        end: (start + len) as u8,
    })
}

#[cfg(test)]
mod tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod profile;
