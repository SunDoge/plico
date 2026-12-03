//! Pack independent leaf layers into one RGBA8 color pass. A viewport keeps
//! each layer's existing projection, and its scissor confines all writes.
//! The parent samples the resulting tiles in its normal painter order.
use super::*;

const SIDE: u32 = 1024;
const MAX_TILES: usize = 64;
const MAX_TILE_INSTANCES: usize = 1024;

#[derive(Default)]
pub(super) struct LayerAtlas {
    target: Option<AtlasTarget>,
    buffers: Vec<LayerBuffers>,
}

struct AtlasTarget {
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
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let image = crate::image::GpuImage::from_view(
            &renderer.device,
            &renderer.atlas_texture.layout,
            &view,
        );
        Self { size, view, image }
    }
}

impl LayerAtlas {
    pub(super) fn bytes(&self) -> u64 {
        self.target.as_ref().map_or(0, |target| {
            u64::from(target.size[0]) * u64::from(target.size[1]) * 4
        }) + self
            .buffers
            .iter()
            .map(|b| b.instances.size() + FrameUniform::SIZE)
            .sum::<u64>()
    }
}

struct Tile {
    origin: [u32; 2],
    size: [u32; 2],
    images: Vec<std::rc::Rc<crate::image::GpuImage>>,
    instances: PreparedInstances,
    run: Option<RunFlush>,
}

type AtlasLayer = (usize, (std::rc::Rc<crate::image::GpuImage>, [f32; 4]));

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
        if self.layer_texture_limit() < SIDE || !items.may_have_layers() {
            return Ok(Vec::new());
        }
        let mut candidates = Vec::new();
        for (index, draw) in items.iter().enumerate() {
            let crate::Draw::Layer(layer) = draw else {
                continue;
            };
            if layer.alpha == 0.
                || layer.raster_filter().is_some()
                || layer.quad.clip.is_some_and(|r| r[2] <= 0. || r[3] <= 0.)
                || self.occlusion_scratch[0]
                    .get(index)
                    .is_some_and(|info| info.culled)
            {
                continue;
            }
            let source = DrawSource::Prepared(&layer.scene);
            if source.iter().any(|draw| {
                matches!(
                    draw,
                    crate::Draw::Layer(_) | crate::Draw::Effect(..) | crate::Draw::ExternalImage(_)
                )
            }) {
                continue;
            }
            let [x, y, w, h] = layer.quad.rect;
            if w <= 0. || h <= 0. || w > SIDE as f32 || h > SIDE as f32 {
                continue;
            }
            candidates.push((index, source, [x, y], [w as u32, h as u32]));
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
        let mut extent = [0, 0];
        let (mut x, mut y, mut row) = (0, 0, 0);
        for (index, source, origin, size) in candidates {
            let [w, h] = size;
            let (left, top, old_row) = if x + w > SIDE {
                (0, y + row, 0)
            } else {
                (x, y, row)
            };
            if top + h > SIDE {
                continue;
            }
            self.layer_depth += 1;
            let prepared = self.encode_items(source, size, origin, encoder);
            self.layer_depth -= 1;
            let prepared = prepared?;
            let images = std::mem::take(&mut self.frame_images);
            self.frame_image_slots.clear();
            if prepared.instances.len() > MAX_TILE_INSTANCES
                || (prepared.instances.len().max(1).next_power_of_two()
                    * std::mem::size_of::<Instance>()) as u64
                    > self.device.limits().max_buffer_size
            {
                continue;
            }

            // Use only identical instance runs so the ordinary per-target
            // class joiner and scissors would produce the same draw.
            let run = if let Some(first) = prepared.instances.first() {
                let class = pipeline_class(first, self.force_general);
                let texture = RunTexture::for_instance(first);
                let mask = RunMask::of(first);
                let plus = |i: &Instance| i.config[2] == 4. && i.config[1] == 1.;
                if prepared.instances.iter().any(|i| {
                    pipeline_class(i, self.force_general) != class
                        || RunTexture::for_instance(i) != texture
                        || RunMask::of(i) != mask
                        || plus(i) != plus(first)
                        || i.erases() != first.erases()
                }) || prepared.scissors.iter().any(|s| s.ring().is_some())
                {
                    self.instance_scratch = prepared.instances;
                    self.scissor_scratch = prepared.scissors;
                    continue;
                }
                if plus(first) {
                    self.ensure_plus_pipeline();
                }
                Some(RunFlush {
                    start: 0,
                    end: prepared.instances.len(),
                    class,
                    texture,
                    mask,
                    plus: plus(first),
                    erase: first.erases(),
                    scissor: None,
                })
            } else {
                None
            };
            if atlas.buffers.len() == tiles.len() {
                atlas.buffers.push(self.new_layer_buffers());
            }
            let buffers = &mut atlas.buffers[tiles.len()];
            if prepared.instances.len() > buffers.capacity {
                buffers.capacity = prepared.instances.len().next_power_of_two();
                buffers.instances = Self::instance_buffer(&self.device, buffers.capacity);
            }
            let upload = Instant::now();
            if !prepared.instances.is_empty() {
                self.queue.write_buffer(
                    &buffers.instances,
                    0,
                    bytemuck::cast_slice(&prepared.instances),
                );
            }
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
                    origin[0],
                    origin[1],
                    left as f32,
                    top as f32,
                ],
            );
            self.frame_budget.upload_ms += upload.elapsed().as_secs_f64() * 1e3;
            self.frame_budget.upload_bytes +=
                uniform_bytes + (std::mem::size_of::<Instance>() * prepared.instances.len()) as u64;
            self.frame_layer_bytes += u64::from(w) * u64::from(h) * 4;
            tiles.push(Tile {
                origin: [left, top],
                size,
                images,
                instances: prepared,
                run,
            });
            extent[0] = extent[0].max(left + w);
            extent[1] = extent[1].max(top + h);
            placements.push((index, [left as f32, top as f32, w as f32, h as f32]));
            (x, y, row) = (left + w, top, old_row.max(h));
        }
        let mut slots = Vec::new();
        if !tiles.is_empty() {
            // Independent power-of-two growth avoids resizing on small changes
            // to the packed footprint. Retain the buffers across target growth.
            let required = extent.map(u32::next_power_of_two);
            let [old_w, old_h] = atlas.target.as_ref().map_or([0, 0], |target| target.size);
            let size = [old_w.max(required[0]), old_h.max(required[1])];
            if size == [old_w, old_h] {
                self.layer_reuses += 1;
            } else {
                atlas.target = Some(AtlasTarget::new(self, size));
                self.layer_allocations += 1;
            }
            let target = atlas
                .target
                .as_ref()
                .expect("atlas target for packed tiles");
            self.batch_stats.layer_atlas_cleared_pixels = u64::from(size[0]) * u64::from(size[1]);
            slots.extend(
                placements
                    .into_iter()
                    .map(|(index, tile)| (index, (target.image.clone(), tile))),
            );
            let started = Instant::now();
            self.layer_depth += 1;
            let stamp = self.color_gpu_stamp();
            self.layer_depth -= 1;
            let mut draws = 0;
            let mut classes = [0; PipelineClass::COUNT];
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Plico isolated color atlas"),
                timestamp_writes: stamp.as_ref().map(|s| s.render()),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            for (tile, buffers) in tiles.into_iter().zip(&atlas.buffers) {
                if let Some(run) = tile.run {
                    let [ox, oy] = tile.origin;
                    let [w, h] = tile.size;
                    pass.set_viewport(ox as f32, oy as f32, w as f32, h as f32, 0., 1.);
                    pass.set_bind_group(0, &buffers.bind, &[]);
                    pass.set_vertex_buffer(0, buffers.instances.slice(..));
                    self.frame_images = tile.images;
                    self.flush_run(
                        &mut pass,
                        run,
                        &tile.instances.instances,
                        &tile.instances.scissors,
                        None,
                        &[[0, 0, w, h]],
                        &mut None,
                        tile.origin,
                        &mut draws,
                        &mut classes,
                    );
                    self.frame_images.clear();
                }
                self.batch_stats.instances += tile.instances.instances.len() as u64;
                self.frame_budget.instances += tile.instances.instances.len() as u64;
                self.instance_scratch = tile.instances.instances;
                self.scissor_scratch = tile.instances.scissors;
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
            self.batch_stats.image_draw_calls += classes[PipelineClass::Image.slot().unwrap()];
        }
        self.layer_atlas = atlas.target.is_some().then_some(atlas);
        Ok(slots)
    }
}
