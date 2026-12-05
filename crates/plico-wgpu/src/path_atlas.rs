//! Pack small rasterized paths into shared textures.

use crate::image::ImageQuad;
use peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};
use rustc_hash::FxHashMap;
use std::{num::NonZeroUsize, sync::Arc};

mod uploads;
use uploads::{MaskUpload, select_uploads};

const WIDTH: u32 = 512;
const MAX_HEIGHT: u32 = 512;
const MAX_PATH_SIDE: u32 = 128;
const MIN_PATHS: usize = 2;

struct Page {
    slots: FxHashMap<u64, (u32, u32)>,
    image: ImageData,
}

pub(crate) struct TransformedAtlas {
    pages: lru::LruCache<Vec<u64>, Page>,
}

impl Default for TransformedAtlas {
    fn default() -> Self {
        Self {
            pages: lru::LruCache::new(NonZeroUsize::new(4).unwrap()),
        }
    }
}

impl TransformedAtlas {
    // A stable set of masks keeps the same texture even when its draws move.
    // Each cached page is bounded by WIDTH * MAX_HEIGHT pixels.
    pub(crate) fn pack(
        &mut self,
        images: &mut [ImageQuad],
        candidates: &mut [usize],
        texture_limit: u32,
    ) {
        if candidates.len() < 2 || texture_limit < WIDTH {
            return;
        }
        let mut key: Vec<_> = candidates
            .iter()
            .map(|&index| images[index].image.data.id())
            .collect();
        key.sort_unstable();
        key.dedup();
        if key.len() < 2 {
            return;
        }
        if let Some(page) = self.pages.get(&key) {
            page.apply(images, candidates);
            return;
        }
        candidates.sort_unstable_by_key(|&index| std::cmp::Reverse(images[index].image.height));
        if let Some(page) = build_page(images, candidates, WIDTH, 2, Some(key.len())) {
            page.apply(images, candidates);
            self.pages.put(key, page);
        }
    }
}

pub(crate) fn pack(images: &mut [ImageQuad], candidates: &mut [usize], texture_limit: u32) {
    if candidates.len() < MIN_PATHS || texture_limit < WIDTH {
        return;
    }
    candidates.sort_unstable_by_key(|&index| std::cmp::Reverse(images[index].image.height));
    // A frame with fewer paths may still benefit from one upload even when
    // its coverage would leave the default-width page mostly empty.
    for width in [WIDTH, 256, 128, 64, 32] {
        if let Some(page) = build_page(images, candidates, width, MIN_PATHS, None) {
            page.apply(images, candidates);
            return;
        }
    }
}

fn build_page(
    images: &[ImageQuad],
    candidates: &[usize],
    page_width: u32,
    min_paths: usize,
    required_slots: Option<usize>,
) -> Option<Page> {
    let mut positions = Vec::with_capacity(candidates.len());
    let mut slots = FxHashMap::default();
    let (mut x, mut y, mut shelf) = (0, 0, 0);
    let mut source_pixels = 0;
    for &index in candidates {
        let image = &images[index].image;
        if image.width > MAX_PATH_SIDE
            || image.height > MAX_PATH_SIDE
            || image.width + 2 > page_width
        {
            continue;
        }
        let id = image.data.id();
        if slots.contains_key(&id) {
            continue;
        }
        let (width, height) = (image.width + 2, image.height + 2);
        if x + width > page_width {
            x = 0;
            y += shelf;
            shelf = 0;
        }
        if y + height > MAX_HEIGHT {
            break;
        }
        positions.push((index, x, y));
        slots.insert(id, (x, y));
        x += width;
        shelf = shelf.max(height);
        source_pixels += image.width * image.height;
    }
    if positions.len() < min_paths || required_slots.is_some_and(|count| slots.len() != count) {
        return None;
    }
    // Round only the height, so similarly sized animated pages can reuse an
    // allocation. Avoid increasing traffic for very sparse batches.
    let height = (y + shelf).next_multiple_of(16);
    if required_slots.is_none() && page_width * height > 2 * source_pixels {
        return None;
    }
    let _pack = tracing::debug_span!(
        target: "plico::perf",
        "wgpu.path_atlas_repack",
        width = page_width,
        height,
        slots = positions.len(),
    )
    .entered();
    let mut pixels = vec![0; (page_width * height * 4) as usize];
    for &(index, x, y) in &positions {
        let image = &images[index].image;
        let width = image.width as usize;
        let stride = width * 4;
        let source = image.data.data();
        // Each quad includes an antialiasing fringe. The duplicated border
        // gives it the same pad sampling as the original standalone texture.
        for row in 0..image.height as usize + 2 {
            let src_y = row.saturating_sub(1).min(image.height as usize - 1);
            let original = &source[src_y * stride..][..stride];
            let offset = ((y as usize + row) * page_width as usize + x as usize) * 4;
            let target = &mut pixels[offset..][..stride + 8];
            target[..4].copy_from_slice(&original[..4]);
            target[4..stride + 4].copy_from_slice(original);
            target[stride + 4..].copy_from_slice(&original[stride - 4..]);
        }
    }
    let page = ImageData {
        data: Blob::new(Arc::new(pixels)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
        width: page_width,
        height,
    };
    Some(Page { image: page, slots })
}

impl Page {
    fn apply(&self, images: &mut [ImageQuad], candidates: &[usize]) {
        let (pw, ph) = (self.image.width as f32, self.image.height as f32);
        for &index in candidates {
            let image = &mut images[index];
            let Some(&(x, y)) = self.slots.get(&image.image.data.id()) else {
                continue;
            };
            image.uv = [
                (x + 1) as f32 / pw,
                (y + 1) as f32 / ph,
                image.image.width as f32 / pw,
                image.image.height as f32 / ph,
            ];
            image.image = self.image.clone();
        }
    }
}

/// Long-lived masks grow from the top; transient masks grow from the bottom.
/// The renderer reclaims transient rows only after submitting the previous
/// frame, so queue order keeps replacement writes after its draws.
pub(crate) struct MaskAtlas {
    texture: wgpu::Texture,
    pub(crate) binding: std::rc::Rc<crate::image::GpuImage>,
    pixels: Vec<u8>,
    slots: FxHashMap<MaskKey, [f32; 4]>,
    transient_slots: FxHashMap<MaskKey, [f32; 4]>,
    previous_transient: FxHashMap<MaskKey, [f32; 4]>,
    lasting: MaskShelves,
    transient: MaskShelves,
    dirty: Vec<MaskUpload>,
    upload_scratch: Vec<MaskUpload>,
    pub(crate) full: bool,
    pub(crate) unsubmitted: bool,
}

type MaskKey = (u64, u32, u32);

#[derive(Default)]
struct MaskShelves {
    rows: Vec<MaskShelf>,
    reserved: u32,
}

struct MaskShelf {
    y: u32,
    height: u32,
    x: u32,
}

impl MaskShelves {
    // MyGO internal/scene/atlas.go (MIT, 2b2ff53d). See licenses/mygo-MIT.txt.
    fn place(&mut self, width: u32, height: u32, free: u32, bottom_up: bool) -> Option<[u32; 2]> {
        let index = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                row.x + width <= WIDTH && (height..=height + height / 4 + 2).contains(&row.height)
            })
            .min_by_key(|(_, row)| row.height)
            .map(|(index, _)| index);
        let row = if let Some(index) = index {
            &mut self.rows[index]
        } else {
            if height > free {
                return None;
            }
            let step = (height / 8).max(4);
            let height = (height.div_ceil(step) * step).min(free);
            let y = if bottom_up {
                MAX_HEIGHT - self.reserved - height
            } else {
                self.reserved
            };
            self.reserved += height;
            self.rows.push(MaskShelf { y, height, x: 0 });
            self.rows.last_mut().unwrap()
        };
        let origin = [row.x, row.y];
        row.x += width;
        Some(origin)
    }
}

impl MaskAtlas {
    pub(crate) const BYTES: usize = (WIDTH * MAX_HEIGHT) as usize;

    pub(crate) fn clip_placement(tile: [f32; 4]) -> f32 {
        // Encode texel coordinates exactly without increasing the per-draw
        // instance size or the uniforms used by backdrop compositing.
        let x = tile[0] * WIDTH as f32;
        let y = tile[1] * MAX_HEIGHT as f32;
        -(1. + x + y * WIDTH as f32)
    }

    pub(crate) fn accepts(image: &ImageData, texture_limit: u32) -> bool {
        Self::accepts_size([image.width, image.height], texture_limit)
    }

    pub(crate) fn accepts_size([width, height]: [u32; 2], texture_limit: u32) -> bool {
        width > 0
            && height > 0
            && width <= MAX_PATH_SIDE
            && height <= MAX_PATH_SIDE
            && texture_limit >= WIDTH
    }

    pub(crate) fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Plico persistent path coverage"),
            size: wgpu::Extent3d {
                width: WIDTH,
                height: MAX_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            #[cfg(not(plico_wgpu_30))]
            texture_binding_view_dimension: None,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let binding = crate::image::GpuImage::from_layer(device, layout, &texture);
        Self {
            texture,
            binding,
            pixels: vec![0; Self::BYTES],
            slots: FxHashMap::default(),
            transient_slots: FxHashMap::default(),
            previous_transient: FxHashMap::default(),
            lasting: MaskShelves::default(),
            transient: MaskShelves::default(),
            dirty: Vec::new(),
            upload_scratch: Vec::new(),
            full: false,
            unsubmitted: false,
        }
    }

    pub(crate) fn begin_frame(&mut self, mut retains_source: impl FnMut(u64) -> bool) {
        debug_assert!(!self.unsubmitted);
        if self
            .transient_slots
            .keys()
            .all(|&(id, _, _)| retains_source(id))
        {
            // The occupied rows still have their current users. Reclaim the
            // whole transient area once a source expires to pack new uploads
            // together instead of leaving holes between live tiles.
            self.previous_transient.clear();
            return;
        }
        std::mem::swap(&mut self.previous_transient, &mut self.transient_slots);
        self.transient_slots.clear();
        self.transient.rows.clear();
        self.transient.reserved = 0;
    }

    pub(crate) fn place(&mut self, image: &ImageData, retain: bool) -> Option<([f32; 4], bool)> {
        self.place_tile(
            image.data.id(),
            [image.width, image.height],
            retain,
            |destination, stride| {
                crate::coverage_pixels::copy_tile(
                    image.data.data(),
                    [image.width, image.height],
                    destination,
                    stride,
                );
            },
        )
    }

    pub(crate) fn place_coverage(
        &mut self,
        image: &crate::mask::CoveragePixels,
        retain: bool,
    ) -> Option<([f32; 4], bool)> {
        let size = [image.width, image.height];
        self.place_tile(image.data.id(), size, retain, |destination, stride| {
            crate::coverage_pixels::copy_coverage_tile(
                image.data.data(),
                size,
                destination,
                stride,
            );
        })
    }

    fn place_tile(
        &mut self,
        id: u64,
        [source_width, source_height]: [u32; 2],
        retain: bool,
        write: impl FnOnce(&mut [u8], usize),
    ) -> Option<([f32; 4], bool)> {
        let key = (id, source_width, source_height);
        if let Some(&tile) = self
            .slots
            .get(&key)
            .or_else(|| self.transient_slots.get(&key))
        {
            self.unsubmitted = true;
            return Some((tile, true));
        }
        if self.full {
            return None;
        }
        let (width, height) = (source_width + 2, source_height + 2);
        let free = MAX_HEIGHT - self.lasting.reserved - self.transient.reserved;
        let lasting = retain || self.previous_transient.contains_key(&key);
        let origin = lasting
            .then(|| self.lasting.place(width, height, free, false))
            .flatten();
        let (origin, slots) = if let Some(origin) = origin {
            (origin, &mut self.slots)
        } else {
            self.full |= lasting && height > MAX_HEIGHT - self.lasting.reserved;
            (
                self.transient.place(width, height, free, true)?,
                &mut self.transient_slots,
            )
        };
        let [x, y] = origin;
        self.unsubmitted = true;
        write(&mut self.pixels[(y * WIDTH + x) as usize..], WIDTH as usize);
        self.dirty
            .push(MaskUpload::new([x, y, x + width, y + height]));
        let tile = [
            (x + 1) as f32 / WIDTH as f32,
            (y + 1) as f32 / MAX_HEIGHT as f32,
            source_width as f32 / WIDTH as f32,
            source_height as f32 / MAX_HEIGHT as f32,
        ];
        slots.insert(key, tile);
        Some((tile, false))
    }

    pub(crate) fn upload(&mut self, queue: &wgpu::Queue) -> u64 {
        let plan = select_uploads(&mut self.dirty, &mut self.upload_scratch);
        let uploads = plan.len() as u64;
        for upload in plan {
            let [x, y, right, bottom] = upload.rect;
            let width = right - x;
            let height = bottom - y;
            let start = (y * WIDTH + x) as usize;
            let end = start + ((height - 1) * WIDTH + width) as usize;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &self.pixels[start..end],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(WIDTH),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.dirty.clear();
        uploads
    }
}
