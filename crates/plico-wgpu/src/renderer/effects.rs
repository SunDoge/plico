use super::*;

fn visit_images(items: DrawSource<'_>, visit: &mut impl FnMut(u64)) {
    let draws = match items {
        DrawSource::Prepared(scene) => return scene.visit_image_sources(visit),
        DrawSource::Borrowed(draws) => draws,
    };
    for draw in draws {
        match draw {
            crate::Draw::Image(image)
            | crate::Draw::PositionedGlyph(crate::image::PositionedGlyph(image)) => {
                visit(image.image.data.id());
            }
            crate::Draw::CoveragePath(image) => visit(image.image.data.id()),
            crate::Draw::SetMask(mask) => visit(mask.image.data.id()),
            crate::Draw::SetCoverage(mask) => visit(mask.image.data.id()),
            crate::Draw::Layer(layer) => layer.scene.visit_image_sources(visit),
            _ => {}
        }
    }
}

fn visit_effects(items: DrawSource<'_>, visit: &mut impl FnMut(&plico_renderer::ShaderEffect)) {
    let draws = match items {
        DrawSource::Prepared(scene) => return scene.visit_effect_sources(visit),
        DrawSource::Borrowed(draws) => draws,
    };
    for draw in draws {
        match draw {
            crate::Draw::Effect(effect, _) => visit(effect),
            crate::Draw::Layer(layer) => layer.scene.visit_effect_sources(visit),
            _ => {}
        }
    }
}
impl Renderer {
    pub(super) fn begin_image_frame(&mut self, items: DrawSource<'_>) -> bool {
        let snapshot = match items {
            DrawSource::Prepared(scene) => scene.image_source_snapshot(),
            DrawSource::Borrowed(_) => None,
        };
        let unchanged = self.images.begin_frame(snapshot);
        if !unchanged {
            visit_images(items, &mut |image| self.images.retain_source(image));
        }
        unchanged
    }

    pub(super) fn prepare_effect_frame(&mut self, items: DrawSource<'_>) -> Result<()> {
        self.frame_effect_draws = 0;
        self.frame_effect_bytes = 0;
        if let Some(effects) = &mut self.effects {
            effects.begin_frame();
        }
        // Ordinary applications without WGSL surfaces do not traverse another
        // copy of the draw graph just to maintain an unused effect cache.
        if self
            .effects
            .as_ref()
            .is_none_or(|effects| effects.resource_stats().0 == 0)
        {
            return Ok(());
        }
        let mut bytes = 0_u64;
        let mut count = 0;
        let mut invalid = false;
        let limit = self.device.limits().max_texture_dimension_2d;
        visit_effects(items, &mut |effect| {
            let [w, h] = effect.physical_size();
            bytes = bytes.saturating_add(u64::from(w) * u64::from(h) * 4);
            count += 1;
            invalid |= w == 0 || h == 0 || u32::from(w) > limit || u32::from(h) > limit;
            if let Some(effects) = &mut self.effects {
                effects.retain_effect(effect);
            }
        });
        if invalid || count > 256 || bytes > 128 * 1024 * 1024 {
            return Err(Error::InvalidInput {
                reason: "WGSL surfaces exceed GPU dimensions, 256 draws or 128 MiB".into(),
            });
        }
        Ok(())
    }
    pub(super) fn render_effect(
        &mut self,
        effect: &plico_renderer::ShaderEffect,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Result<std::rc::Rc<crate::image::GpuImage>> {
        let [w, h] = effect.physical_size();
        self.frame_effect_draws += 1;
        self.frame_effect_bytes = self
            .frame_effect_bytes
            .saturating_add(u64::from(w) * u64::from(h) * 4);
        let limit = self.device.limits().max_texture_dimension_2d;
        if w == 0
            || h == 0
            || u32::from(w) > limit
            || u32::from(h) > limit
            || self.frame_effect_draws > 256
            || self.frame_effect_bytes > 128 * 1024 * 1024
        {
            return Err(Error::InvalidInput {
                reason: "WGSL surfaces exceed GPU dimensions, 256 draws or 128 MiB".into(),
            });
        }
        let effects = self.effects.get_or_insert_with(|| {
            let mut effects = crate::shader::ShaderRenderer::new(&self.device);
            effects.begin_frame();
            effects
        });
        // A browser WebGPU error scope resolves asynchronously. The authored
        // shader interface has already been validated before reaching this pass.
        #[cfg(not(target_arch = "wasm32"))]
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let image = effects.render_image(
            effect,
            &self.device,
            &self.queue,
            encoder,
            &self.atlas_texture.layout,
        );
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(error) = pollster::block_on(scope.pop()) {
            return Err(Error::Shader {
                message: error.to_string(),
            });
        }
        Ok(image)
    }
    /// Positioned-text cache: faces, unique retained source bytes, raster
    /// entries and raster/position payload bytes. Source bytes may be shared
    /// file mappings; this is not process RSS or newly allocated memory.
    pub fn positioned_glyph_cache_stats(&self) -> (usize, usize, usize, usize) {
        self.glyphs.borrow().stats()
    }

    #[cfg(any(
        all(
            feature = "system-text",
            any(target_os = "linux", target_os = "macos", target_os = "windows")
        ),
        all(feature = "web", target_arch = "wasm32"),
    ))]
    pub(crate) fn install_positioned_ink_measurer(&self, text: &mut plico_renderer::TextContext) {
        let glyphs = std::rc::Rc::downgrade(&self.glyphs);
        text.set_positioned_ink_measurer(move |command| {
            glyphs.upgrade()?.borrow_mut().measure_ink(command)
        });
    }
    /// Drop native positioned-font and bitmap caches; retained scenes can still
    /// own already prepared bitmap resources.
    pub fn trim_positioned_glyph_cache(&mut self) {
        self.positioned_glyph_atlas = None;
        self.positioned_glyph_atlas_height = crate::positioned_glyph_atlas::INITIAL_HEIGHT;
        #[cfg(not(target_arch = "wasm32"))]
        {
            *self.glyphs.borrow_mut() = Default::default();
        }
    }
    /// Live effect targets, pixel payload and cached pipelines.
    pub fn effect_cache_stats(&self) -> (usize, u64, usize) {
        self.effects
            .as_ref()
            .map_or((0, 0, 0), |effects| effects.resource_stats())
    }
    /// Discard derived effect resources while preserving final retained pixels.
    pub fn trim_effect_cache(&mut self) {
        self.effects = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Affine;
    use plico_renderer::{Scene, ShaderEffectId, ShaderEffectSource, TextContext};
    use std::time::Instant;

    #[test]
    #[ignore = "requires a working wgpu adapter"]
    fn backdrop_views_keep_their_array_layer_and_mip_range() {
        use crate::backdrop_pool::{Kind, Pool};

        let renderer = pollster::block_on(Renderer::new()).unwrap();
        let mut pool = Pool::default();
        let entry = pool.acquire(&renderer.device, [16; 2], 2, 3, Kind::Array);
        let left = entry.sampled_view(0, 3);
        let right = entry.sampled_view(1, 3);
        assert_ne!(left, right);
        pool.begin_frame();
        let entry = pool.acquire(&renderer.device, [16; 2], 2, 3, Kind::Array);
        assert_eq!(entry.sampled_view(0, 3), left);
        assert_eq!(entry.sampled_view(1, 3), right);
        let reduced = entry.sampled_view(1, 2);
        assert_ne!(reduced, right);
        assert_eq!(entry.sampled_view(1, 2), reduced);
        assert_eq!(entry.sampled_view(0, 3), left);
        pool.begin_frame();
        let replacement = pool.acquire(&renderer.device, [32; 2], 2, 3, Kind::Array);
        assert_ne!(replacement.sampled_view(0, 3), left);
    }

    #[test]
    #[ignore = "manual Release benchmark; requires a working wgpu adapter"]
    fn profile_direct_backdrop_bindings() {
        const SIZE: [u32; 2] = [256, 128];
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let source = ShaderEffectSource::with_backdrop(
            "fn plico_effect(uv:vec2f)->vec4f {return plico_backdrop_at(uv).bgra;}",
            true,
        )
        .unwrap();
        for index in 0..32 {
            let mut paint = plico_renderer::widget::PaintContext::new(16., 16., 1., &mut text);
            paint.draw_shader_effect(ShaderEffectId::new(), source.clone(), 0., [].into());
            scene.append_scene(
                paint.finish(),
                Affine::translate((
                    f64::from(index % 8) * 32. + 8.,
                    f64::from(index / 8) * 32. + 8.,
                )),
            );
        }
        for separate in [false, true] {
            let mut renderer = pollster::block_on(Renderer::new()).unwrap();
            renderer.force_separate_backdrops(separate);
            let mut samples = Vec::new();
            for frame in 0..141 {
                let red = if frame % 2 == 0 { 0.25 } else { 0.5 };
                let plan = renderer
                    .plan_scene_frame(&scene, SIZE, [red, 0., 0.75, 1.], false)
                    .unwrap();
                let start = Instant::now();
                let commands = renderer.encode_scene_plan(plan).unwrap();
                let elapsed = start.elapsed();
                let pixels = renderer.read_frame(commands, SIZE).unwrap();
                let offset = (16 * SIZE[0] as usize + 16) * 4;
                assert_eq!(
                    &pixels[offset..offset + 4],
                    &[191, 0, 64 + 64 * (frame % 2) as u8, 255]
                );
                assert_eq!(renderer.batch_stats().backdrop_copies, 32);
                if frame > 20 {
                    samples.push(elapsed);
                }
            }
            samples.sort_unstable();
            eprintln!(
                "32 backdrop effects separate={separate}: encode p50={:?} p95={:?}",
                samples[samples.len() / 2],
                samples[samples.len() * 95 / 100]
            );
        }
    }

    #[test]
    #[ignore = "requires a working wgpu adapter"]
    fn sampled_effect_binding_follows_the_output_texture() {
        let mut renderer = pollster::block_on(Renderer::new()).unwrap();
        let mut text = TextContext::new();
        let id = ShaderEffectId::new();
        let source = ShaderEffectSource::new(
            "fn plico_effect(_uv:vec2f)->vec4f {return vec4f(plico.values[0].x,0.,1.,1.);}",
        )
        .unwrap();
        let mut encode = |width, red| {
            let mut paint = plico_renderer::widget::PaintContext::new(width, 16., 1., &mut text);
            paint.draw_shader_effect(id, source.clone(), 0., [red].into());
            let prepared = renderer.prepare_scene(&paint.finish(), [32, 16]).unwrap();
            let items = DrawSource::Prepared(&prepared);
            let crate::Draw::Effect(effect, _) = items.iter().next().unwrap() else {
                panic!("expected a shader surface");
            };
            renderer.prepare_effect_frame(items).unwrap();
            let mut encoder = renderer.device.create_command_encoder(&Default::default());
            let image = renderer.render_effect(effect, &mut encoder).unwrap();
            renderer.queue.submit([encoder.finish()]);
            renderer.effects.as_mut().unwrap().finish_frame();
            image
        };
        let original = encode(16., 0.25);
        let unchanged = encode(16., 0.25);
        let animated = encode(16., 0.5);
        let resized = encode(32., 0.5);
        assert!(std::rc::Rc::ptr_eq(&original, &unchanged));
        assert!(std::rc::Rc::ptr_eq(&original, &animated));
        assert!(!std::rc::Rc::ptr_eq(&original, &resized));
    }

    #[test]
    #[ignore = "manual Release benchmark; requires a working wgpu adapter"]
    fn profile_offscreen_effect_binding_reuse() {
        const SIZE: [u32; 2] = [128, 128];
        let mut text = TextContext::new();
        let source = ShaderEffectSource::new(
            "fn plico_effect(_uv:vec2f)->vec4f {return vec4f(plico.values[0].x,0.,1.,1.);}",
        )
        .unwrap();
        let ids: [_; 64] = std::array::from_fn(|_| ShaderEffectId::new());
        let scenes = [0.25, 0.5].map(|red| {
            let mut scene = Scene::new();
            for (index, id) in ids.into_iter().enumerate() {
                let mut paint = plico_renderer::widget::PaintContext::new(16., 16., 1., &mut text);
                paint.draw_shader_effect(id, source.clone(), 0., [red].into());
                scene.append_scene(
                    paint.finish(),
                    Affine::translate(((index % 8) as f64 * 16., (index / 8) as f64 * 16.)),
                );
            }
            scene
        });
        for animated in [false, true] {
            let mut renderer = pollster::block_on(Renderer::new()).unwrap();
            let mut samples = Vec::new();
            for frame in 0..141 {
                let index = usize::from(animated) * (frame % 2);
                let plan = renderer
                    .plan_scene_frame(&scenes[index], SIZE, [0.; 4], false)
                    .unwrap();
                let start = Instant::now();
                let commands = renderer.encode_scene_plan(plan).unwrap();
                let elapsed = start.elapsed();
                let pixels = renderer.read_frame(commands, SIZE).unwrap();
                assert_eq!(&pixels[..4], &[64 + 64 * index as u8, 0, 255, 255]);
                assert_eq!(renderer.effect_cache_stats().0, 64);
                if frame > 20 {
                    samples.push(elapsed);
                }
            }
            samples.sort_unstable();
            eprintln!(
                "64 effects animated={animated}: encode p50={:?} p95={:?}",
                samples[samples.len() / 2],
                samples[samples.len() * 95 / 100]
            );
        }
    }
}
