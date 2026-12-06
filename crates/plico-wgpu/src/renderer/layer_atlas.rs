//! Pack independent leaf layers into one RGBA8 color pass. A viewport keeps
//! each layer's existing projection, and its scissor confines all writes.
//! The parent samples the resulting tiles in its normal painter order.
use super::{layers::LayerVersion, *};

const SIDE: u32 = 1024;
const MAX_TILES: usize = 64;
const MAX_TILE_INSTANCES: usize = 1024;

#[derive(Default)]
pub(super) struct LayerAtlas {
    target: Option<AtlasTarget>,
    buffers: Vec<LayerBuffers>,
    scratch: Vec<PassScratch>,
    committed: Vec<TileVersion>,
    pending: Option<Vec<TileVersion>>,
}

struct TileVersion {
    rect: [u32; 4],
    version: LayerVersion,
}

// Search by occupied edges rather than individual pixels. If a row has
// no fitting gap, its first possible improvement is an obstacle's bottom.
fn vacant_origin(
    [width, height]: [u32; 2],
    bounds: [u32; 2],
    placed: &[TileVersion],
) -> Option<[u32; 2]> {
    let max_x = bounds[0].checked_sub(width)?;
    let max_y = bounds[1].checked_sub(height)?;
    let mut y = 0;
    while y <= max_y {
        let mut next_y = bounds[1];
        let mut x = 0;
        while x <= max_x {
            let mut next_x = x;
            for tile in placed {
                let [left, top, w, h] = tile.rect;
                let right = left + w;
                let bottom = top + h;
                if x < right && left < x + width && y < bottom && top < y + height {
                    next_x = next_x.max(right);
                    next_y = next_y.min(bottom);
                }
            }
            if next_x == x {
                return Some([x, y]);
            }
            x = next_x;
        }
        y = next_y;
    }
    None
}

struct AtlasTarget {
    texture: wgpu::Texture,
    size: [u32; 2],
    view: wgpu::TextureView,
    image: std::rc::Rc<crate::image::GpuImage>,
}

impl AtlasTarget {
    fn new(renderer: &Renderer, size: [u32; 2]) -> Self {
        let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Plico isolated color atlas"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            #[cfg(not(plico_wgpu_30))]
            texture_binding_view_dimension: None,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let image = crate::image::GpuImage::from_view(
            &renderer.device,
            &renderer.atlas_texture.layout,
            &view,
        );
        Self {
            texture,
            size,
            view,
            image,
        }
    }
}

impl LayerAtlas {
    pub(super) fn finish_writes(&mut self, submitted: bool) {
        if let Some(pending) = self.pending.take()
            && submitted
        {
            self.committed = pending;
        }
    }

    pub(super) fn bytes(&self) -> u64 {
        self.target.as_ref().map_or(0, |target| {
            u64::from(target.size[0]) * u64::from(target.size[1]) * 4
        }) + self
            .buffers
            .iter()
            .map(|b| b.instances.size() + FrameUniform::SIZE)
            .sum::<u64>()
    }

    pub(super) fn staging_bytes(&self) -> usize {
        self.scratch.iter().map(PassScratch::instance_bytes).sum()
    }

    pub(super) fn trim_scratch(&mut self) {
        self.scratch = Vec::new();
    }
}

struct Tile {
    origin: [u32; 2],
    world_origin: [f32; 2],
    size: [u32; 2],
    run: Option<RunFlush>,
}

type AtlasLayer = (usize, (std::rc::Rc<crate::image::GpuImage>, [f32; 4]));

#[cfg(test)]
#[test]
#[ignore = "manual release benchmark; requires a working wgpu adapter"]
fn profile_prepared_layer_discovery() {
    use kurbo::{Affine, Rect};
    use plico_renderer::Scene;
    use std::hint::black_box;

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut scene = Scene::new();
    let fill = |scene: &mut Scene, rect: &Rect| {
        scene.fill(
            peniko::Fill::NonZero,
            Affine::IDENTITY,
            peniko::Color::WHITE,
            None,
            rect,
        );
    };
    for row in 0..4 {
        for i in 0..1024 {
            let x = f64::from(i % 32);
            let y = f64::from(row * 40 + i / 32);
            fill(&mut scene, &Rect::new(x, y, x + 1., y + 1.));
        }
        let clip = Rect::new(40., f64::from(row * 40), 60., f64::from(row * 40 + 32));
        scene.push_layer(
            peniko::BlendMode::default(),
            0.5,
            Affine::IDENTITY,
            &clip,
            None,
        );
        fill(&mut scene, &clip);
        scene.pop_layer();
    }
    let prepared = renderer.prepare_scene(&scene, [128, 192]).unwrap();
    let source = DrawSource::Prepared(&prepared);
    for indexed in [false, true, true, false, false, true] {
        let start = Instant::now();
        for _ in 0..10_000 {
            let source = black_box(source);
            let found = if indexed {
                source.layers().fold(0, |sum, (index, _)| sum + index)
            } else {
                source.iter().enumerate().fold(0, |sum, (index, draw)| {
                    sum + if matches!(draw, crate::Draw::Layer(_)) {
                        index
                    } else {
                        0
                    }
                })
            };
            assert_eq!(black_box(found), 10_252);
        }
        eprintln!(
            "indexed={indexed} {:.3} µs",
            start.elapsed().as_secs_f64() * 100.
        );
    }
}

impl Renderer {
    pub(super) fn encode_atlas_layers(
        &mut self,
        items: DrawSource<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Result<Vec<AtlasLayer>> {
        #[cfg(test)]
        if self.force_separate_layers {
            return Ok(Vec::new());
        }
        if self.layer_texture_limit() < SIDE {
            return Ok(Vec::new());
        }
        let mut candidates = Vec::new();
        for (index, layer) in items.layers() {
            if layer.alpha == 0.
                || layer.raster_filter().is_some()
                || layer.quad.clip.is_some_and(|r| r[2] <= 0. || r[3] <= 0.)
                || self.occlusion_scratch[0]
                    .get(index)
                    .is_some_and(|info| info.culled)
                || !layer.scene.is_atlas_leaf()
            {
                continue;
            }
            let [x, y, w, h] = layer.quad.rect;
            if w <= 0. || h <= 0. || w > SIDE as f32 || h > SIDE as f32 {
                continue;
            }
            candidates.push((index, layer, [x, y], [w as u32, h as u32]));
            if candidates.len() == MAX_TILES {
                break;
            }
        }
        if candidates.is_empty() || (candidates.len() == 1 && self.layer_atlas.is_none()) {
            return Ok(Vec::new());
        }
        let mut atlas = self.layer_atlas.take().unwrap_or_default();
        let mut tiles = Vec::new();
        let mut placements = Vec::new();
        let mut slots = Vec::new();
        let mut versions = Vec::new();
        let mut occupied = [false; MAX_TILES];
        let mut dirty = Vec::new();
        let mut extent = [0, 0];
        let target_size = atlas.target.as_ref().map_or([0, 0], |target| target.size);
        // Claim matching tiles before assigning any writes. A later layer
        // may still sample a tile even after its painter order changes.
        for (index, layer, origin, size) in candidates {
            if let Some(raster) = self.reuse_layer_raster(layer, None) {
                slots.push((index, (raster.image, [0.; 4])));
                continue;
            }
            let retained = atlas
                .committed
                .iter()
                .enumerate()
                .find(|(_, tile)| tile.version.matches(layer, None));
            #[cfg(test)]
            let retained = retained.filter(|_| !self.force_layer_repaint);
            if let Some((slot, tile)) = retained {
                let [x, y, w, h] = tile.rect;
                if !std::mem::replace(&mut occupied[slot], true) {
                    versions.push(TileVersion {
                        rect: tile.rect,
                        version: LayerVersion::new(layer, None),
                    });
                }
                extent[0] = extent[0].max(x + w);
                extent[1] = extent[1].max(y + h);
                placements.push((index, tile.rect.map(|p| p as f32)));
            } else {
                dirty.push((index, layer, origin, size));
            }
        }
        let reused = placements.len();
        for (index, layer, origin, size) in dirty {
            let [w, h] = size;
            let Some([left, top]) = vacant_origin(size, target_size, &versions)
                .or_else(|| vacant_origin(size, [SIDE; 2], &versions))
            else {
                continue;
            };
            let slot = tiles.len();
            if atlas.scratch.len() == slot {
                atlas.scratch.push(PassScratch::default());
            }
            let scratch = &mut atlas.scratch[slot];
            self.prepare_atlas_tile(scratch, layer, size, origin, encoder)?;
            let capacity = scratch.instances.len() + usize::from(!atlas.committed.is_empty());
            if scratch.instances.len() > MAX_TILE_INSTANCES
                || (capacity.max(1).next_power_of_two() * std::mem::size_of::<Instance>()) as u64
                    > self.device.limits().max_buffer_size
            {
                *scratch = PassScratch::default();
                continue;
            }

            // Use only identical instance runs so the ordinary per-target
            // class joiner and scissors would produce the same draw.
            let run = if let Some(first) = scratch.instances.first() {
                let class = pipeline_class(first, self.force_general);
                let texture = RunTexture::for_instance(first);
                let mask = RunMask::of(first);
                let plus = |i: &Instance| i.config[2] == 4. && i.config[1] == 1.;
                if scratch.instances.iter().any(|i| {
                    pipeline_class(i, self.force_general) != class
                        || RunTexture::for_instance(i) != texture
                        || RunMask::of(i) != mask
                        || plus(i) != plus(first)
                        || i.erases() != first.erases()
                        || i.vertex_count() != first.vertex_count()
                }) || scratch.scissors.iter().any(|s| s.ring().is_some())
                {
                    scratch.clear_references();
                    continue;
                }
                if plus(first) {
                    self.ensure_plus_pipeline();
                }
                Some(RunFlush {
                    start: 0,
                    end: scratch.instances.len(),
                    class,
                    texture,
                    mask,
                    plus: plus(first),
                    erase: first.erases(),
                    scissor: None,
                    vertex_count: first.vertex_count(),
                })
            } else {
                None
            };
            self.frame_layer_bytes += u64::from(w) * u64::from(h) * 4;
            tiles.push(Tile {
                origin: [left, top],
                world_origin: origin,
                size,
                run,
            });
            versions.push(TileVersion {
                rect: [left, top, w, h],
                version: LayerVersion::new(layer, None),
            });
            extent[0] = extent[0].max(left + w);
            extent[1] = extent[1].max(top + h);
            placements.push((index, [left as f32, top as f32, w as f32, h as f32]));
        }
        if !placements.is_empty() {
            // Independent power-of-two growth avoids resizing on small changes
            // to the packed footprint. Retain the buffers across target growth.
            let required = extent.map(u32::next_power_of_two);
            let [old_w, old_h] = atlas.target.as_ref().map_or([0, 0], |target| target.size);
            let size = [old_w.max(required[0]), old_h.max(required[1])];
            if size == [old_w, old_h] {
                self.layer_reuses += 1;
            } else {
                let next = AtlasTarget::new(self, size);
                if reused > 0 {
                    let prior = atlas.target.as_ref().expect("committed atlas");
                    encoder.copy_texture_to_texture(
                        prior.texture.as_image_copy(),
                        next.texture.as_image_copy(),
                        wgpu::Extent3d {
                            width: old_w,
                            height: old_h,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                atlas.target = Some(next);
                atlas.committed.clear();
                self.layer_allocations += 1;
            }
            let target = atlas
                .target
                .as_ref()
                .expect("atlas target for packed tiles");
            slots.extend(
                placements
                    .into_iter()
                    .map(|(index, tile)| (index, (target.image.clone(), tile))),
            );
            slots.sort_unstable_by_key(|(index, _)| *index);
            if !tiles.is_empty() {
                atlas.pending = Some(versions);
                self.draw_atlas_tiles(encoder, &mut atlas, tiles, reused > 0);
            }
        }
        self.layer_atlas = atlas.target.is_some().then_some(atlas);
        Ok(slots)
    }

    fn prepare_atlas_tile(
        &mut self,
        scratch: &mut PassScratch,
        layer: &crate::scene::PreparedLayer,
        size: [u32; 2],
        origin: [f32; 2],
        encoder: &mut wgpu::CommandEncoder,
    ) -> Result<()> {
        // All accepted tiles are live until the shared render pass. Hold
        // their staging in the same ordinal slots as their GPU buffers.
        std::mem::swap(&mut self.pass_scratch, scratch);
        self.layer_depth += 1;
        let result = self
            .encode_items(
                DrawSource::Prepared(&layer.scene),
                size,
                origin,
                encoder,
                false,
            )
            .map(|prepared| {
                self.pass_scratch.instances = prepared.instances;
                self.pass_scratch.scissors = prepared.scissors;
            });
        self.layer_depth -= 1;
        std::mem::swap(&mut self.pass_scratch, scratch);
        result
    }

    fn draw_atlas_tiles(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        atlas: &mut LayerAtlas,
        tiles: Vec<Tile>,
        preserve: bool,
    ) {
        let target = atlas
            .target
            .as_ref()
            .expect("atlas target for packed tiles");
        let upload = Instant::now();
        for (index, (tile, scratch)) in tiles.iter().zip(&mut atlas.scratch).enumerate() {
            let [w, h] = tile.size;
            if preserve {
                // Draw the transparent clear in the tile's viewport, after
                // loading the unchanged neighbors from last frame.
                scratch.instances.push(Instance {
                    rect: [0., 0., w as f32, h as f32],
                    ..bytemuck::Zeroable::zeroed()
                });
            }
            if atlas.buffers.len() == index {
                atlas.buffers.push(self.new_layer_buffers());
            }
            let buffers = &mut atlas.buffers[index];
            let count = scratch.instances.len();
            if count > buffers.capacity {
                buffers.capacity = count.next_power_of_two();
                buffers.instances = Self::instance_buffer(&self.device, buffers.capacity);
            }
            if count > 0 {
                self.queue.write_buffer(
                    &buffers.instances,
                    0,
                    bytemuck::cast_slice(&scratch.instances),
                );
            }
            let [ox, oy] = tile.world_origin;
            let [left, top] = tile.origin;
            let uniform_bytes = buffers.frame.write(
                &self.queue,
                [
                    w as f32,
                    h as f32,
                    0.,
                    1.,
                    0.,
                    0.,
                    0.,
                    0.,
                    ox,
                    oy,
                    left as f32,
                    top as f32,
                ],
            );
            self.frame_budget.upload_bytes +=
                uniform_bytes + (std::mem::size_of::<Instance>() * count) as u64;
        }
        self.frame_budget.upload_ms += upload.elapsed().as_secs_f64() * 1e3;
        self.batch_stats.layer_atlas_cleared_pixels = if preserve {
            tiles
                .iter()
                .map(|tile| u64::from(tile.size[0]) * u64::from(tile.size[1]))
                .sum()
        } else {
            u64::from(target.size[0]) * u64::from(target.size[1])
        };
        let started = Instant::now();
        self.layer_depth += 1;
        let stamp = self.color_gpu_stamp();
        self.layer_depth -= 1;
        let mut draws = 0;
        let mut classes = [0; PipelineClass::COUNT];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Plico isolated color atlas"),
            timestamp_writes: stamp.as_ref().map(|s| s.render()),
            color_attachments: &[Some(crate::pass::color_attachment(
                &target.view,
                if preserve {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                },
            ))],
            ..Default::default()
        });
        for ((tile, buffers), scratch) in tiles
            .into_iter()
            .zip(&atlas.buffers)
            .zip(&mut atlas.scratch)
        {
            let [ox, oy] = tile.origin;
            let [w, h] = tile.size;
            if preserve || tile.run.is_some() {
                pass.set_viewport(ox as f32, oy as f32, w as f32, h as f32, 0., 1.);
                pass.set_bind_group(0, &buffers.bind, &[]);
                pass.set_vertex_buffer(0, buffers.instances.slice(..));
            }
            if preserve {
                scratch.instances.pop();
                let clear = scratch.instances.len() as u32;
                pass.set_scissor_rect(ox, oy, w, h);
                pass.set_pipeline(&self.pipelines.clear_pipeline);
                pass.draw(0..6, clear..clear + 1);
                self.batch_stats.clears += 1;
                self.batch_stats.clear_draw_calls += 1;
            }
            if let Some(run) = tile.run {
                std::mem::swap(&mut self.pass_scratch.images, &mut scratch.images);
                self.flush_run(
                    &mut pass,
                    run,
                    &scratch.instances,
                    &scratch.scissors,
                    None,
                    &[[0, 0, w, h]],
                    &mut super::encode::DrawPassState::default(),
                    tile.origin,
                    &mut draws,
                    &mut classes,
                );
                std::mem::swap(&mut self.pass_scratch.images, &mut scratch.images);
            }
            self.batch_stats.instances += scratch.instances.len() as u64;
            self.frame_budget.instances += scratch.instances.len() as u64;
            scratch.clear_references();
        }
        self.batch_stats.passes += 1;
        self.batch_stats.layer_color_passes += 1;
        self.batch_stats.draw_calls += draws;
        self.frame_budget.draw_calls += draws;
        drop(pass);
        self.frame_budget.encode_ms += started.elapsed().as_secs_f64() * 1e3;
        self.batch_stats.plain_draw_calls += classes[PipelineClass::Plain.slot().unwrap()];
        self.batch_stats.fill_draw_calls += classes[PipelineClass::Fill.slot().unwrap()]
            + classes[PipelineClass::Contour.slot().unwrap()];
        self.batch_stats.shadow_draw_calls += classes[PipelineClass::Shadow.slot().unwrap()];
        self.batch_stats.glyph_draw_calls += classes[PipelineClass::Glyph.slot().unwrap()];
        self.batch_stats.color_glyph_draw_calls +=
            classes[PipelineClass::ColorGlyph.slot().unwrap()];
        self.batch_stats.image_draw_calls += classes[PipelineClass::Image.slot().unwrap()]
            + classes[PipelineClass::PathGradient.slot().unwrap()];
    }
}
