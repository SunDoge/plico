use super::occlusion::{Visibility, intersect, rect};
use super::ring::{coverage_ring_scissors, ring_scissors};
use super::*;

impl Instance {
    /// Common geometry for a quad with no mask and full texture coordinates.
    /// Draw-specific branches pack the remaining shader slots.
    #[inline]
    fn for_quad(q: &Quad, [width, height]: [u32; 2]) -> Self {
        Self {
            rect: q.rect,
            clip: q.clip.unwrap_or([0., 0., width as f32, height as f32]),
            uv: [0., 0., 1., 1.],
            clip_params: [f32::from(q.clip_antialias), 0., 0., 0.],
            ..bytemuck::Zeroable::zeroed()
        }
    }
}

// Fuse only adjacent source-over draws. Keep both scene commands intact for
// damage tracking, cached fragments and partial redraws.
pub(super) fn merged_border_color(fill: &Quad, rim: &Quad) -> Option<[f32; 4]> {
    if rim.border_width <= 0.
        || fill.rect != rim.rect
        || fill.radii != rim.radii
        || fill.shadow_smoothing != rim.shadow_smoothing
        || fill.clip != rim.clip
        || fill.clip_radii != rim.clip_radii
        || fill.clip_contour != rim.clip_contour
        || fill.clip_antialias != rim.clip_antialias
        || fill.colors[0] != fill.colors[1]
        || rim.colors[0] != rim.colors[1]
    {
        return None;
    }
    if rim.shadow_smoothing > 0. {
        Some(rim.colors[0])
    } else {
        (rim.colors[0][3] == 0.).then_some(rim.border_color)
    }
}

fn merge_border(instance: &mut Instance, fill: &Quad, rim: &Quad) -> bool {
    let Some(color) = merged_border_color(fill, rim) else {
        return false;
    };
    instance.border = color;
    instance.config[1] = rim.border_width;
    // Negative gradient mode denotes a solid border painted over a full fill.
    instance.clip_params[1] = -1.;
    true
}

// Outside the corner reach on either axis, shadow_contour_coverage
// only needs a straight edge. Inset the longer axis to skip more pixels.
fn shadow_core(caster: [f32; 4], radius: f32) -> Option<[f32; 4]> {
    let [left, top, right, bottom] = rect(caster, 2.)?;
    let reach = 1.7 * radius;
    let core = if caster[2] < caster[3] {
        [left, top + reach, right, bottom - reach]
    } else {
        [left + reach, top, right - reach, bottom]
    };
    (radius >= 0. && core[0] < core[2] && core[1] < core[3]).then_some(core)
}

fn draw_clip_contour(draw: crate::Draw<'_>) -> ([f32; 4], Option<[f32; 4]>) {
    let adjusted = |clip: Option<[f32; 4]>, radii: [f32; 4]| {
        clip.map_or([0.; 4], |clip| {
            if radii.iter().any(|radius| *radius < 0.) {
                // The clip reduction proved that the curves fit their quadrants.
                radii
            } else {
                shrink_radii([clip[2], clip[3]], radii)
            }
        })
    };
    let quad = |quad: &Quad| (adjusted(quad.clip, quad.clip_radii), quad.clip_contour);
    match draw {
        crate::Draw::Quad(value) | crate::Draw::Erase(value) | crate::Draw::Effect(_, value) => {
            quad(value)
        }
        crate::Draw::Image(image)
        | crate::Draw::PositionedGlyph(crate::image::PositionedGlyph(image)) => quad(&image.quad),
        crate::Draw::CoveragePath(path) => quad(&path.quad),
        crate::Draw::ExternalImage(image) => quad(&image.quad),
        crate::Draw::Layer(layer) => quad(&layer.quad),
        crate::Draw::SetMask(_) | crate::Draw::SetCoverage(_) | crate::Draw::ResetMask => {
            ([0.; 4], None)
        }
        #[cfg(all(target_os = "linux", feature = "system-text"))]
        crate::Draw::Text(run) => (adjusted(run.clip, run.clip_radii), run.clip_contour),
    }
}

fn validate_culled_draw(renderer: &Renderer, draw: crate::Draw<'_>, _size: [u32; 2]) -> Result<()> {
    match draw {
        crate::Draw::Quad(quad) | crate::Draw::Erase(quad) | crate::Draw::Effect(_, quad) => {
            quad.validate()
        }
        crate::Draw::Image(image)
        | crate::Draw::PositionedGlyph(crate::image::PositionedGlyph(image)) => {
            image.validate()?;
            renderer.validate_image_source(&image.image)
        }
        crate::Draw::CoveragePath(path) => {
            path.quad.validate()?;
            crate::image::ImageCache::validate_coverage(&renderer.device, &path.image)
        }
        crate::Draw::ExternalImage(image) => image.quad.validate(),
        crate::Draw::Layer(layer) => layer.quad.validate(),
        crate::Draw::SetMask(_) | crate::Draw::SetCoverage(_) | crate::Draw::ResetMask => Ok(()),
        #[cfg(all(target_os = "linux", feature = "system-text"))]
        crate::Draw::Text(run) => run.validated_clip(_size).map(|_| ()),
    }
}

fn validate_mask_rect(rect: [f32; 4], size: [u32; 2]) -> Result<()> {
    if !rect.iter().all(|v| v.is_finite() && v.fract() == 0.)
        || rect[2..] != size.map(|value| value as f32)
    {
        return Err(Error::InvalidInput {
            reason: "invalid mask rectangle".into(),
        });
    }
    Ok(())
}

impl Renderer {
    fn pack_mask(&mut self, image: &peniko::ImageData, retain: bool) -> Result<Option<[f32; 4]>> {
        if !crate::path_atlas::MaskAtlas::accepts(
            image,
            self.device.limits().max_texture_dimension_2d,
        ) {
            return Ok(None);
        }
        crate::image::ImageCache::validate_source(&self.device, image)?;
        let placed = self.coverage_atlas().place(image, retain);
        Ok(self.count_mask_hit(placed))
    }

    fn pack_coverage(
        &mut self,
        image: &crate::mask::CoveragePixels,
        retain: bool,
    ) -> Option<[f32; 4]> {
        if !crate::path_atlas::MaskAtlas::accepts_size(
            [image.width, image.height],
            self.layer_texture_limit(),
        ) {
            return None;
        }
        let placed = self.coverage_atlas().place_coverage(image, retain);
        self.count_mask_hit(placed)
    }

    fn coverage_atlas(&mut self) -> &mut crate::path_atlas::MaskAtlas {
        self.path_masks.get_or_insert_with(|| {
            self.images.count_shared_binding();
            crate::path_atlas::MaskAtlas::new(&self.device, &self.atlas_texture.layout)
        })
    }

    fn count_mask_hit(&mut self, placed: Option<([f32; 4], bool)>) -> Option<[f32; 4]> {
        placed.map(|(tile, hit)| {
            self.images.hits += u64::from(hit);
            tile
        })
    }

    pub(super) fn prepare_instances(
        &mut self,
        items: DrawSource<'_>,
        size: [u32; 2],
        origin: [f32; 2],
        encoder: &mut wgpu::CommandEncoder,
        background_count: usize,
        regions: Option<&[[u32; 4]]>,
    ) -> Result<PreparedInstances> {
        #[cfg(all(target_os = "linux", feature = "system-text"))]
        {
            let result = self.encode_items(items, size, origin, encoder, background_count, regions);
            let result = if matches!(
                result,
                Err(Error::Text {
                    source: plico_text::text::Error::AtlasFull
                })
            ) {
                self.atlas
                    .as_mut()
                    .expect("atlas full implies atlas exists")
                    .clear();
                self.text_stats.recycled_frames += 1;
                self.encode_items(items, size, origin, encoder, background_count, regions)
            } else {
                result
            };
            let instances = result?;
            self.upload_glyphs();
            Ok(instances)
        }
        #[cfg(not(all(target_os = "linux", feature = "system-text")))]
        self.encode_items(items, size, origin, encoder, background_count, regions)
    }
    #[cfg(all(target_os = "linux", feature = "system-text"))]
    pub(super) fn prepare_layer_text(
        &mut self,
        items: DrawSource<'_>,
        size: [u32; 2],
        retained_tiles: &[(usize, [u32; 4])],
    ) -> Result<()> {
        let _preflight =
            tracing::debug_span!(target: "plico::perf", "wgpu.warm_layer_text").entered();
        // Reserve the drawing graph's glyphs before recording any child pass.
        self.warm_layer_text(items, size, retained_tiles)?;
        // Publish the texture before a dirty tile captures its bind group.
        self.upload_glyphs();
        Ok(())
    }

    #[cfg(all(target_os = "linux", feature = "system-text"))]
    fn warm_layer_text(
        &mut self,
        items: DrawSource<'_>,
        size: [u32; 2],
        mut retained_tiles: &[(usize, [u32; 4])],
    ) -> Result<()> {
        for (index, item) in items.iter().enumerate() {
            match &item {
                crate::Draw::Text(run) => {
                    self.encode_text(run, size, 1., |_| {})?;
                }
                crate::Draw::Layer(layer)
                    if layer.alpha > 0.
                        && !layer.quad.clip.is_some_and(|r| r[2] <= 0. || r[3] <= 0.) =>
                {
                    // Atlas hits arrive in painter order and keep their pixels
                    // even when dirty tiles require growth or fall back.
                    if let Some((_, remaining)) = retained_tiles
                        .split_first()
                        .filter(|(tile, _)| tile.0 == index)
                    {
                        retained_tiles = remaining;
                        continue;
                    }
                    if self
                        .submitted_layer_raster_slot(layer, layer.raster_filter())
                        .is_none()
                    {
                        self.warm_layer_text(DrawSource::Prepared(&layer.scene), size, &[])?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    /// Root color-target and optional CPU-readback buffer payload bytes.
    /// Excludes layer pools, swapchain images, driver overhead and in-flight resources.
    pub fn target_storage_bytes(&self) -> (u64, u64) {
        self.target.as_ref().map_or((0, 0), |target| {
            (
                target.extent().map(u64::from).into_iter().product::<u64>() * 4,
                target.readback.as_ref().map_or(0, wgpu::Buffer::size),
            )
        })
    }
    /// Release the retained offscreen target and its readback buffer.
    /// A compositor-owned presented frame is unaffected. Further rendering must
    /// rebuild the target and its complete contents, even for an unchanged scene.
    pub fn trim_frame_target(&mut self) {
        if let Some(blitter) = &mut self.blitter {
            blitter.clear_source();
        }
        self.target = None;
        self.invalidate_scene_damage();
    }
    /// Release derived frame caches and process already completed GPU work.
    /// Retained final pixels stay available. This does not wait for a GPU fence
    /// or schedule more polling; pending work keeps its own resource references.
    /// Like device polling/readback, this may run queued completion callbacks.
    pub fn trim_caches(&mut self) -> Result<()> {
        self.trim_derived_caches(false)
    }

    pub(crate) fn trim_derived_caches(&mut self, visible_idle: bool) -> Result<()> {
        self.trim_readback_buffer();
        self.trim_geometry_buffers();
        self.trim_raster_cache();
        self.trim_image_cache();
        self.trim_layer_pool();
        if visible_idle {
            if let Some(effects) = &mut self.effects {
                effects.trim_frame_resources();
            }
        } else {
            self.trim_effect_cache();
        }
        // trim_image_cache already released the GPU glyph atlas.
        if visible_idle && cfg!(target_os = "linux") {
            #[cfg(target_os = "linux")]
            self.glyphs.borrow_mut().trim_visible();
        } else {
            self.trim_positioned_glyph_cache();
        }
        #[cfg(all(
            any(target_os = "linux", target_os = "windows", target_os = "macos"),
            feature = "system-text"
        ))]
        self.trim_text_cache();
        self.device
            .poll(wgpu::PollType::Poll)
            .map(|_| ())
            .context(crate::PollSnafu)
    }
    /// Current instance GPU buffer and CPU staging capacity, in bytes. Excludes
    /// buffers still owned by encoded/submitted GPU work; this is not process RSS.
    pub fn instance_storage_bytes(&self) -> (u64, usize) {
        (
            self.instances.size()
                + if self.instances == self.startup_instances {
                    0
                } else {
                    self.startup_instances.size()
                },
            self.pass_scratch.instance_bytes()
                + self
                    .layer_pass_scratch
                    .iter()
                    .map(PassScratch::instance_bytes)
                    .sum::<usize>()
                + self
                    .layer_atlas
                    .as_ref()
                    .map_or(0, |atlas| atlas.staging_bytes())
                + self.layer_content_scratch.scratch_bytes()
                + self
                    .layer_pool
                    .iter()
                    .filter_map(|slot| slot.as_ref()?.contents.as_ref()?.local.as_deref())
                    .map(super::layer_content::Content::bytes)
                    .sum::<usize>(),
        )
    }
    /// Return the instance stream to startup capacity and release CPU frame scratch.
    /// Retained pixels and pipelines stay valid. Encoded/submitted commands own
    /// their old GPU buffers independently until that work is released.
    pub fn trim_geometry_buffers(&mut self) {
        self.baseline = None;
        self.fragments = None;
        self.instance_upload = None;
        self.pass_scratch = PassScratch::default();
        self.layer_pass_scratch = Vec::new();
        self.occlusion_scratch = Vec::new();
        self.layer_content_scratch = Default::default();
        if let Some(atlas) = &mut self.layer_atlas {
            atlas.trim_scratch();
        }
        if self.capacity > INITIAL_INSTANCE_CAPACITY {
            self.capacity = INITIAL_INSTANCE_CAPACITY;
            self.instances = self.startup_instances.clone();
        }
    }
    /// Release the optional screenshot/readback buffer without changing final pixels.
    /// A later capture allocates it again; normal window submission does not need it.
    pub fn trim_readback_buffer(&mut self) {
        if let Some(target) = &mut self.target {
            target.readback = None;
        }
    }
    /// Statistics for the last encoding attempt; skipped window presentation
    /// without encoding leaves the previous statistics intact.
    pub fn batch_stats(&self) -> FrameBatchStats {
        self.batch_stats
    }
    pub(super) fn clear_frame_images(&mut self) {
        self.pass_scratch.clear_images();
    }
    pub(super) fn clear_frame_references(&mut self) {
        self.pass_scratch.clear_references();
    }
    pub(super) fn intern_frame_image(
        &mut self,
        image: std::rc::Rc<crate::image::GpuImage>,
    ) -> usize {
        // Pointer identity is local to this pass, and every registered resource
        // is strongly owned by this pass's current/saved frame_images. The
        // map and owners are saved/restored together for nested layers.
        // No pointer is dereferenced or retained as a cross-frame resource ID.
        let identity = std::rc::Rc::as_ptr(&image) as usize;
        *self
            .pass_scratch
            .image_slots
            .entry(identity)
            .or_insert_with(|| {
                let slot = self.pass_scratch.images.len();
                self.pass_scratch.images.push(image);
                slot
            })
    }
    pub(super) fn encode_items(
        &mut self,
        items: DrawSource<'_>,
        size: [u32; 2],
        origin: [f32; 2],
        encoder: &mut wgpu::CommandEncoder,
        background_count: usize,
        regions: Option<&[[u32; 4]]>,
    ) -> Result<PreparedInstances> {
        // A child layer may grow the shared atlas in the middle of this batch.
        // Use one denominator for the whole batch and fix up only on growth.
        #[cfg(all(target_os = "linux", feature = "system-text"))]
        let uv_height = self.atlas_texture.texture.height() as f32;
        let mut instances = std::mem::take(&mut self.pass_scratch.instances);
        instances.clear();
        let mut scissors = std::mem::take(&mut self.pass_scratch.scissors);
        scissors.clear();
        self.clear_frame_references();
        let depth = self.layer_depth as usize;
        self.occlusion_scratch.resize_with(
            self.occlusion_scratch.len().max(depth + 1),
            occlusion::Plan::default,
        );
        let plan = &mut self.occlusion_scratch[depth];
        if self.force_no_occlusion_culling {
            plan.clear();
        } else {
            let target = occlusion::replay_target(depth, origin, size, regions);
            #[cfg(test)]
            let target = target.filter(|_| !self.profile_no_partial_occlusion);
            self.batch_stats.occlusion_culled_draws +=
                plan.build_regions(items, background_count, target, regions);
            self.batch_stats.occlusion_clipped_pixels += plan.saved_pixels;
        }
        let mut batched_layers = if depth == 0 {
            self.encode_atlas_layers(items, size, encoder, regions.is_some())?
        } else {
            super::layer_atlas::AtlasLayers::default()
        };
        // A backend without in-pass timestamp queries can still collect each
        // filter's endpoints by giving it an individual pass.
        let mut filters = (self
            .device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES)
            || self
                .gpu_timer
                .as_ref()
                .is_none_or(|timer| !timer.records_stages()))
        .then(Vec::new);
        let mut active_mask: Option<(f32, [f32; 4])> = None;
        let mut last_image = None;
        let mut glyph_slot = None;
        let glyph_atlas_supported = crate::positioned_glyph_atlas::PositionedGlyphAtlas::supported(
            self.layer_texture_limit(),
        );
        let mut pending_fill = None;
        for (index, item) in items.iter().enumerate().skip(background_count) {
            let previous_fill = pending_fill.take();
            let (analytic_clip, contour_rect) = draw_clip_contour(item);
            if analytic_clip != [0.; 4] && active_mask.is_some() {
                return Err(Error::InvalidInput {
                    reason: "analytic rounded clip cannot share a coverage mask".into(),
                });
            }
            let visibility = self.occlusion_scratch[depth].visibility(index);
            if visibility == Visibility::Culled {
                validate_culled_draw(self, item, size)?;
                continue;
            }
            let first = instances.len();
            match &item {
                crate::Draw::SetMask(mask) => {
                    validate_mask_rect(mask.rect, [mask.image.width, mask.image.height])?;
                    let placement = match self.pack_mask(&mask.image, false)? {
                        Some(tile) => crate::path_atlas::MaskAtlas::clip_placement(tile),
                        None => {
                            let image = self.images.get_mask(
                                &self.device,
                                &self.queue,
                                &self.atlas_texture.layout,
                                &mask.image,
                            )?;
                            self.intern_frame_image(image) as f32 + 1.
                        }
                    };
                    active_mask = Some((placement, mask.rect));
                }
                crate::Draw::SetCoverage(mask) => {
                    validate_mask_rect(mask.rect, [mask.image.width, mask.image.height])?;
                    let tile = self.pack_coverage(&mask.image, false);
                    let placement = if let Some(tile) = tile {
                        crate::path_atlas::MaskAtlas::clip_placement(tile)
                    } else {
                        let image = self.images.get_coverage(
                            &self.device,
                            &self.queue,
                            &self.atlas_texture.layout,
                            &mask.image,
                        )?;
                        self.intern_frame_image(image) as f32 + 1.
                    };
                    active_mask = Some((placement, mask.rect));
                }
                crate::Draw::ResetMask => active_mask = None,

                crate::Draw::Quad(q) | crate::Draw::Erase(q) => {
                    q.validate()?;
                    if q.rect[2] <= 0. || q.rect[3] <= 0. {
                        continue;
                    }
                    let erase = matches!(item, crate::Draw::Erase(_));
                    if erase {
                        self.ensure_erase_pipeline();
                    }
                    if !erase
                        && !q.material
                        && q.shadow_sigma == 0.
                        && q.shadow_hole.is_none()
                        && q.geometry == crate::QuadGeometry::AxisAligned
                    {
                        if q.border_width == 0. {
                            pending_fill = Some(*q);
                        } else if let Some(fill) = previous_fill
                            && merge_border(&mut instances[first - 1], fill, q)
                        {
                            continue;
                        }
                    }
                    let mut border = q.border_color;
                    let mut cast_radius = None;
                    let (orientation, curve) = match q.geometry {
                        crate::QuadGeometry::AxisAligned => ([0.; 4], None),
                        crate::QuadGeometry::OuterShadowCutout { rect, radius } => {
                            border = rect;
                            cast_radius = Some(radius);
                            ([0.; 4], None)
                        }
                        crate::QuadGeometry::Rotated(values) => (values, None),
                        crate::QuadGeometry::EllipticalRing { axes, inner_ratio } => {
                            ([0.; 4], Some((7., inner_ratio, 0., axes)))
                        }
                        crate::QuadGeometry::CircularArc {
                            directions,
                            center,
                            radius,
                            half_width,
                            round,
                            long,
                        } => {
                            border = [center[0], center[1], radius, 0.];
                            let flags = f32::from(round) + 2. * f32::from(long);
                            ([0.; 4], Some((8., half_width, flags, directions)))
                        }
                    };
                    let local_size = if orientation[2] > 0. {
                        [orientation[2], orientation[3]]
                    } else {
                        [q.rect[2], q.rect[3]]
                    };
                    let radii = shrink_radii(local_size, q.radii);
                    instances.push(Instance {
                        radii,
                        color: q.colors[0],
                        color2: q.colors[1],
                        border,
                        config: [
                            q.radii[0],
                            if let Some((_, width, _, _)) = curve {
                                width
                            } else if let Some(radius) = cast_radius {
                                radius
                            } else if q.shadow_hole.is_some() {
                                q.shadow_sigma
                            } else {
                                q.border_width
                            },
                            if let Some((mode, _, _, _)) = curve {
                                mode
                            } else if cast_radius.is_some() {
                                Instance::OUTER_SHADOW
                            } else if q.shadow_hole.is_some() {
                                6.
                            } else if q.shadow_sigma > 0. || q.shadow_smoothing > 0. {
                                5.
                            } else if q.material {
                                1.
                            } else {
                                0.
                            },
                            if let Some((_, _, flags, _)) = curve {
                                flags
                            } else if q.shadow_sigma > 0.
                                || q.shadow_hole.is_some()
                                || cast_radius.is_some()
                                || q.shadow_smoothing > 0.
                            {
                                q.shadow_smoothing
                            } else {
                                q.parameter
                            },
                        ],
                        uv: orientation,
                        gradient: if let Some((_, _, _, geometry)) = curve {
                            geometry
                        } else if let Some(hole) = q.shadow_hole {
                            hole
                        } else if cast_radius.is_some()
                            || q.shadow_sigma > 0.
                            || q.shadow_smoothing > 0.
                        {
                            [
                                4. * q.shadow_sigma,
                                q.shadow_sigma,
                                q.rect[2] - 8. * q.shadow_sigma,
                                q.rect[3] - 8. * q.shadow_sigma,
                            ]
                        } else {
                            q.gradient
                        },
                        clip_params: [
                            f32::from(q.clip_antialias),
                            if q.gradient_premultiplied { 1. } else { 0. },
                            0.,
                            if erase { Instance::ERASE } else { 0. },
                        ],
                        ..Instance::for_quad(q, size)
                    });
                }
                crate::Draw::Effect(effect, q) => {
                    q.validate()?;
                    if effect.reads_backdrop() {
                        // Backdrop readers sample what the frame paints before
                        // them; that content is drawn by the pass this instance
                        // belongs to. Encode a placeholder here; encode_frame_at
                        // splits the pass at it, copies the target and renders
                        // the effect between the two halves (mygo's Backdrop
                        // step between batches).
                        self.pass_scratch.backdrops.push((*effect).clone());
                        instances.push(Instance {
                            color: [0., 0., 0., 2.], // kind: backdrop marker
                            config: [6., 0., 0., (self.pass_scratch.backdrops.len() - 1) as f32],
                            uv: [0.; 4],
                            ..Instance::for_quad(q, size)
                        });
                    } else {
                        let resource = self.render_effect(effect, encoder)?;
                        let slot = self.intern_frame_image(resource);
                        instances.push(Instance {
                            color: [0., 0., 0., 1.],
                            config: [0., 0., 4., slot as f32],
                            ..Instance::for_quad(q, size)
                        });
                    }
                }
                crate::Draw::Layer(layer) => {
                    if layer.alpha == 0.
                        || layer
                            .quad
                            .clip
                            .is_some_and(|clip| clip[2] <= 0. || clip[3] <= 0.)
                    {
                        continue;
                    }
                    let deferred = layer.scene.reads_backdrop();
                    let mut atlas_tile = [0.; 4];
                    let slot = if deferred {
                        let slot = self.pass_scratch.deferred_layers.len();
                        self.pass_scratch.deferred_layers.push((*layer).clone());
                        slot
                    } else if let Some((slot, tile)) =
                        batched_layers.at(self.layer_atlas.as_ref(), index)
                    {
                        atlas_tile = tile;
                        slot
                    } else {
                        let resource = self.render_layer(layer, None, encoder, filters.as_mut())?;
                        self.intern_frame_image(resource.image)
                    };
                    let q = &layer.quad;
                    instances.push(Instance {
                        radii: shrink_radii([q.rect[2], q.rect[3]], q.radii),
                        color: [0., 0., 0., if deferred { 3. } else { layer.alpha }],
                        border: atlas_tile,
                        config: [0., if layer.additive { 1. } else { 0. }, 4., slot as f32],
                        clip_params: [
                            f32::from(q.clip_antialias),
                            0.,
                            0.,
                            if atlas_tile[2] > 0. { -2. } else { 0. },
                        ],
                        ..Instance::for_quad(q, size)
                    });
                }
                crate::Draw::Image(image)
                | crate::Draw::PositionedGlyph(crate::image::PositionedGlyph(image)) => {
                    let q = &image.quad;
                    image.validate()?;
                    if q.rect[2] <= 0. || q.rect[3] <= 0. {
                        continue;
                    }
                    let mut atlas_tile = image.transformed_path_atlas_tile();
                    let mut coverage_channel = 2.;
                    let glyph_uv = if matches!(item, crate::Draw::PositionedGlyph(_))
                        && glyph_atlas_supported
                    {
                        self.positioned_glyph_atlas
                            .get_or_insert_with(|| {
                                crate::positioned_glyph_atlas::PositionedGlyphAtlas::new(
                                    &self.device,
                                    &self.atlas_texture.layout,
                                    self.positioned_glyph_atlas_height,
                                )
                            })
                            .place(&image.image)
                    } else {
                        None
                    };
                    if let Some(uv) = glyph_uv {
                        let slot = *glyph_slot.get_or_insert_with(|| {
                            let binding = self
                                .positioned_glyph_atlas
                                .as_ref()
                                .unwrap()
                                .page
                                .binding
                                .clone();
                            self.intern_frame_image(binding)
                        });
                        // The raster already includes glyph AA and maps to
                        // whole device pixels. Sample it like a color glyph.
                        instances.push(Instance {
                            color: [0., 0., 0., image.alpha],
                            config: [0., 0., 3., (slot + 1) as f32],
                            uv,
                            ..Instance::for_quad(q, size)
                        });
                    } else {
                        let path_tint =
                            matches!(image.tint, Some(crate::image::ImageTint::PathCoverage(_)));
                        let aligned_mask =
                            matches!(image.tint, Some(crate::image::ImageTint::Color(_)))
                                && q.rect[2..]
                                    == [image.image.width as f32, image.image.height as f32]
                                && q.rect[0].fract() == 0.
                                && q.rect[1].fract() == 0.;
                        let resource = if image.quality == peniko::ImageQuality::Low
                            && image.extend == [peniko::Extend::Pad; 2]
                            && image.uv == [0., 0., 1., 1.]
                            && image.uv_transform.is_none()
                            && (path_tint || aligned_mask)
                        {
                            // Pixel-aligned icon coverage can share the same
                            // atlas as paths. Leave transient tiles reclaimable.
                            self.pack_mask(&image.image, path_tint)?.map(|tile| {
                                atlas_tile = Some(tile);
                                coverage_channel = 3.;
                                self.path_masks.as_ref().unwrap().page.binding.clone()
                            })
                        } else {
                            None
                        };
                        let (slot, mip_levels) = if let Some(resource) = resource {
                            let mip_levels = resource.mip_levels;
                            (self.intern_frame_image(resource), mip_levels)
                        } else {
                            let sampling = crate::image::ImageSampling {
                                quality: image.quality,
                                extend: image.extend,
                                // Packed nearest-sampled subimages have no mip chain.
                                mipmaps: atlas_tile.is_none()
                                    && (image.quality != peniko::ImageQuality::Low
                                        || image.uv == [0., 0., 1., 1.]),
                                sample_mips: image.quality != peniko::ImageQuality::Low
                                    && image.may_minify(),
                            };
                            let key = sampling.binding_key(&image.image);
                            // Geometry and text drawn through the native atlas
                            // don't affect the image LRU. After another access,
                            // look up the image again to preserve its recency.
                            if let Some((access, old_key, binding)) = &last_image
                                && *old_key == key
                                && *access == self.images.access_count()
                            {
                                *binding
                            } else {
                                let resource = self.images.get(
                                    &self.device,
                                    &self.queue,
                                    &self.atlas_texture.layout,
                                    &image.image,
                                    &key,
                                )?;
                                let mip_levels = resource.mip_levels;
                                let binding = (self.intern_frame_image(resource), mip_levels);
                                last_image = Some((self.images.access_count(), key, binding));
                                binding
                            }
                        };
                        let (color, mask_mode) = match image.tint {
                            Some(crate::image::ImageTint::Color([r, g, b, a])) => {
                                let mask_mode = if atlas_tile.is_some() { 4. } else { 1. };
                                ([r, g, b, a * image.alpha], mask_mode)
                            }
                            Some(crate::image::ImageTint::PathCoverage(rgba)) => {
                                (rgba.map(|value| f32::from(value) / 255.), coverage_channel)
                            }
                            None => ([0., 0., 0., image.alpha], 0.),
                        };
                        instances.push(Instance {
                            radii: shrink_radii([q.rect[2], q.rect[3]], q.radii),
                            color,
                            color2: [
                                mip_levels as f32,
                                f32::from(image.grayscale),
                                mask_mode,
                                image.alpha,
                            ],
                            border: atlas_tile.unwrap_or([0.; 4]),
                            config: [image.mip_lod(mip_levels), 0., 4., slot as f32],
                            uv: image
                                .uv_transform
                                .map_or(image.uv, |m| [m[0], m[1], m[2], m[3]]),
                            gradient: {
                                let mode = |v| match v {
                                    peniko::Extend::Pad => 0.,
                                    peniko::Extend::Repeat => 1.,
                                    peniko::Extend::Reflect => 2.,
                                };
                                [
                                    mode(image.extend[0]),
                                    mode(image.extend[1]),
                                    image.uv_transform.map_or(0., |m| m[4]),
                                    image.uv_transform.map_or(0., |m| m[5]),
                                ]
                            },
                            clip_params: [
                                if q.clip_antialias { 1. } else { 0. },
                                if image.uv_transform.is_some() { 1. } else { 0. },
                                0.,
                                if image.quality == peniko::ImageQuality::High {
                                    1.
                                } else if image.quality == peniko::ImageQuality::Low {
                                    -1.
                                } else {
                                    0.
                                },
                            ],
                            ..Instance::for_quad(q, size)
                        });
                    }
                }
                crate::Draw::CoveragePath(path) => {
                    let q = &path.quad;
                    q.validate()?;
                    if q.rect[2] <= 0. || q.rect[3] <= 0. {
                        continue;
                    }
                    let (colors, mask_mode, retain) = match &path.tint {
                        crate::image::CoverageTint::Path(bytes) => {
                            (bytes.map(|byte| f32::from(byte) / 255.), 3., true)
                        }
                        crate::image::CoverageTint::Image(color) => (*color, 4., false),
                        crate::image::CoverageTint::Gradient(_) => ([0.; 4], 0., true),
                    };
                    let tile = self.pack_coverage(&path.image, retain);
                    let resource = if tile.is_some() {
                        self.path_masks.as_ref().unwrap().page.binding.clone()
                    } else {
                        self.images.get_coverage(
                            &self.device,
                            &self.queue,
                            &self.atlas_texture.layout,
                            &path.image,
                        )?
                    };
                    let slot = self.intern_frame_image(resource);
                    let mut instance = Instance {
                        radii: shrink_radii([q.rect[2], q.rect[3]], q.radii),
                        color: colors,
                        color2: [1., f32::from(path.grayscale), mask_mode, 1.],
                        border: tile.unwrap_or([0.; 4]),
                        config: [0., 0., 4., slot as f32],
                        clip_params: [f32::from(q.clip_antialias), 0., 0., -1.],
                        ..Instance::for_quad(q, size)
                    };
                    if let crate::image::CoverageTint::Gradient(gradient) = &path.tint {
                        // Gradient masks derive texture coordinates from the rectangle and
                        // have no corner radii. Use those slots for the extra stop colors.
                        [instance.color, instance.color2, instance.uv, instance.radii] =
                            gradient.colors;
                        instance.config[0] = gradient.mode;
                        instance.config[1] = gradient.stops[0];
                        instance.gradient = gradient.parameters;
                        instance.clip_params[1] = gradient.stops[2];
                        instance.clip_params[3] = gradient.stops[3];
                    }
                    instances.push(instance);
                }
                crate::Draw::ExternalImage(image) => {
                    let q = &image.quad;
                    q.validate()?;
                    if q.rect[2] <= 0. || q.rect[3] <= 0. {
                        continue;
                    }
                    let (resource, colorimetry, chroma_offset, kind) = if let Some(video) =
                        image.surface.downcast_ref::<crate::ExternalNv12Texture>()
                    {
                        let layout = &self.pipelines.video(&self.device).binding_layout;
                        let (colorimetry, chroma_offset) = video.shader_parameters();
                        let resource = std::rc::Rc::new(crate::image::GpuImage {
                            bind: video.binding(&self.device, layout),
                            mip_levels: 1,
                        });
                        (resource, colorimetry, chroma_offset, Instance::VIDEO)
                    } else {
                        let texture = image
                            .surface
                            .downcast_ref::<crate::ExternalTexture>()
                            .ok_or_else(|| Error::Unsupported {
                                command: 0,
                                reason: "external image is not a wgpu texture".into(),
                            })?;
                        let resource = crate::image::GpuImage::from_layer(
                            &self.device,
                            &self.atlas_texture.layout,
                            texture.texture(),
                        );
                        (resource, [1., 0., 0., 0.], [0.; 4], 4.)
                    };
                    let slot = self.intern_frame_image(resource);
                    instances.push(Instance {
                        radii: shrink_radii([q.rect[2], q.rect[3]], q.radii),
                        color: [0., 0., 0., image.alpha],
                        color2: colorimetry,
                        config: [0., 0., kind, slot as f32],
                        gradient: chroma_offset,
                        ..Instance::for_quad(q, size)
                    });
                }
                #[cfg(all(target_os = "linux", feature = "system-text"))]
                crate::Draw::Text(run) => {
                    self.encode_text(run, size, uv_height, |instance| instances.push(instance))?
                }
            }
            if analytic_clip != [0.; 4] {
                for instance in &mut instances[first..] {
                    if let Some(contour) = contour_rect {
                        // Mode >= 3 stores a continuous radius with a separate
                        // contour rectangle. The visible clip is independent.
                        instance.clip_params[0] = 3. - analytic_clip[0];
                        instance.mask_rect = contour;
                    } else {
                        instance.clip_params[0] = 2.;
                        instance.mask_rect = analytic_clip;
                    }
                    self.batch_stats.analytic_clip_draws += 1;
                }
            }
            if let Some((placement, rect)) = active_mask {
                for instance in &mut instances[first..] {
                    instance.clip_params[2] = placement;
                    instance.mask_rect = rect;
                }
            }
            scissors.resize(instances.len(), InstanceScissor::None);
            if let Visibility::Clipped(span) = visibility {
                debug_assert_eq!(instances.len(), first + 1);
                scissors[first] = InstanceScissor::Visible(span);
                self.batch_stats.occlusion_clipped_draws += 1;
            }
            if !self.force_no_ring_splitting
                && let Some(instance) = instances.get_mut(first)
                && instance.config[2] == Instance::OUTER_SHADOW
            {
                // MyGO shadowCore excludes the caster's fully covered center.
                // Generate the four remaining strips in one instanced draw.
                let [x, y, w, h] = instance.border;
                let caster = [instance.rect[0] + x, instance.rect[1] + y, w, h];
                if let Some(bounds) = rect(instance.rect, -1.)
                    && let Some(core) = shadow_core(caster, instance.config[1])
                    && let Some(core) = intersect(bounds, core)
                {
                    let area = (core[2] - core[0]) * (core[3] - core[1]);
                    let full_area = (bounds[2] - bounds[0]) * (bounds[3] - bounds[1]);
                    if area >= 4096. && 4. * area >= full_area {
                        instance.uv = core;
                        self.batch_stats.ring_split_quads += 1;
                    }
                }
            }
            if !self.force_no_ring_splitting
                && instances.len() == first + 1
                && let Some(strips) = match item {
                    crate::Draw::Quad(quad) => ring_scissors(quad, size, origin),
                    crate::Draw::CoveragePath(path)
                        if !matches!(path.tint, crate::image::CoverageTint::Gradient(_)) =>
                    {
                        coverage_ring_scissors(path, size, origin)
                    }
                    _ => None,
                }
            {
                if matches!(item, crate::Draw::CoveragePath(_)) {
                    // Generate the four strips in the vertex shader so they
                    // share one mask binding, draw, and instance upload.
                    let [x, y, w, h] = strips.core;
                    instances[first].config[1] = Instance::COVERAGE_RING;
                    instances[first].gradient = [
                        x as f32 + origin[0],
                        y as f32 + origin[1],
                        (x + w) as f32 + origin[0],
                        (y + h) as f32 + origin[1],
                    ];
                } else {
                    let strips = strips.as_slice();
                    let instance = instances[first];
                    scissors[first] = InstanceScissor::Bounds(strips[0]);
                    for strip in &strips[1..] {
                        instances.push(instance);
                        scissors.push(InstanceScissor::Bounds(*strip));
                    }
                }
                self.batch_stats.ring_split_quads += 1;
            }
            #[cfg(test)]
            let skip_clip = !self.profile_no_clip_skip;
            #[cfg(not(test))]
            let skip_clip = true;
            if skip_clip {
                for instance in &mut instances[first..] {
                    self.batch_stats.clip_coverage_skips += u64::from(skip_interior_clip(instance));
                }
            }
            if instances.len() > 1_000_000 {
                return Err(Error::InvalidInput {
                    reason: "too many visible instances".into(),
                });
            }
        }
        if let Some(filters) = filters.filter(|filters| !filters.is_empty()) {
            // These layers have independent sources. Their outputs first become
            // visible to this target at composition, after the batch completes.
            self.blur
                .as_ref()
                .expect("queued foreground filters have a compute pipeline")
                .encode_many(encoder, &filters);
        }
        #[cfg(all(target_os = "linux", feature = "system-text"))]
        if let Some(atlas) = &self.atlas {
            let height = atlas.height() as f32;
            if height > uv_height {
                let scale = uv_height / height;
                for instance in &mut instances {
                    if matches!(instance.config[2], 2. | 3.) && instance.config[3] == 0. {
                        instance.uv[1] *= scale;
                        instance.uv[3] *= scale;
                    }
                }
            }
        }
        Ok(PreparedInstances {
            instances,
            scissors,
        })
    }
}

#[test]
fn shadow_core_preserves_corner_reach_on_the_long_axis() {
    assert_eq!(
        shadow_core([0.25, 0.5, 100., 20.], 10.),
        Some([19.25, 2.5, 81.25, 18.5])
    );
    assert_eq!(
        shadow_core([0.5, 0.25, 20., 100.], 10.),
        Some([2.5, 19.25, 18.5, 81.25])
    );
    assert_eq!(shadow_core([0., 0., 20., 20.], 10.), None);
    assert_eq!(shadow_core([0., 0., 4., 100.], 2.), None);
}
