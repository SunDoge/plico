use super::PreparedScene;
use plico_renderer::ShaderEffect;

impl PreparedScene {
    /// Image retention tracks source IDs. The order of the draws using each
    /// resource is irrelevant here and stays in the painter stream.
    pub(crate) fn visit_image_sources(&self, visit: &mut impl FnMut(u64)) {
        for image in &self.payloads.images {
            visit(image.image.data.id());
        }
        for path in &self.payloads.coverage_paths {
            visit(path.image.data.id());
        }
        for mask in &self.payloads.masks {
            visit(mask.image.data.id());
        }
        for layer in &self.payloads.layers {
            layer.scene.visit_image_sources(visit);
        }
        // Replayed fill runs can carry coverage masks even without image draws.
        for run in &self.replay_runs {
            run.scene.visit_image_sources(visit);
        }
    }

    /// Keep one visit per occurrence. Effect targets and resource budgets
    /// count repeated use of the same effect separately.
    pub(crate) fn visit_effect_sources(&self, visit: &mut impl FnMut(&ShaderEffect)) {
        // A directly replayed fill run cannot contain an effect.
        if !self.has_effects {
            return;
        }
        for (effect, _) in &self.payloads.effects {
            visit(effect);
        }
        for layer in &self.payloads.layers {
            layer.scene.visit_effect_sources(visit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Draw, Renderer};
    use kurbo::{Affine, Circle, Rect, Shape};
    use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
    use plico_renderer::{PaintScene, Scene, ShaderEffectId, ShaderEffectSource, TextContext};
    use std::{collections::HashMap, sync::Arc};

    #[test]
    #[ignore = "requires a working wgpu adapter"]
    fn resource_tables_match_painter_stream_occurrences() {
        let mut renderer = pollster::block_on(Renderer::new()).unwrap();
        let mut run = Scene::new();
        run.push_clip_layer(Affine::IDENTITY, &Circle::new((24., 24.), 21.));
        for i in 0..160 {
            let x = f64::from(i % 16) * 2.5 + 4.;
            let y = f64::from(i / 16) * 4. + 4.;
            run.fill(
                peniko::Fill::NonZero,
                Affine::IDENTITY,
                peniko::Color::WHITE,
                None,
                &Rect::new(x, y, x + 2., y + 4.),
            );
        }
        run.pop_layer();

        let id = ShaderEffectId::new();
        let mut text = TextContext::new();
        let mut paint = plico_renderer::widget::PaintContext::new(32., 32., 1., &mut text);
        paint.draw_shader_effect(
            id,
            ShaderEffectSource::new("fn plico_effect(uv: vec2f) -> vec4f { return vec4f(1.); }")
                .unwrap(),
            0.,
            [].into(),
        );
        let effect = paint.finish();
        let image = ImageBrush::new(ImageData {
            data: Blob::new(Arc::new(vec![255; 4])),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::AlphaPremultiplied,
            width: 1,
            height: 1,
        });
        let mut scene = Scene::new();
        scene.append_cached_scene(run.clone(), Affine::IDENTITY);
        scene.push_layer(
            peniko::BlendMode::default(),
            0.5,
            Affine::IDENTITY,
            &Rect::new(0., 0., 64., 64.),
            None,
            None,
        );
        scene.draw_image((&image).into(), Affine::scale(32.));
        scene.append_scene(effect.clone(), Affine::IDENTITY);
        scene.pop_layer();
        scene.append_scene(effect, Affine::IDENTITY);
        scene.append_cached_scene(run, Affine::IDENTITY);
        scene.fill(
            peniko::Fill::NonZero,
            Affine::IDENTITY,
            peniko::Color::WHITE,
            None,
            &Circle::new((51., 51.), 8.).to_path(0.1),
        );
        let prepared = renderer.prepare_scene(&scene, [64, 64]).unwrap();
        assert_eq!(prepared.replay_runs.len(), 2);

        fn walk(
            scene: &PreparedScene,
            images: &mut impl FnMut(u64),
            effects: &mut impl FnMut(&ShaderEffect),
        ) {
            for draw in scene.draw_iter() {
                match draw {
                    Draw::Image(image) => images(image.image.data.id()),
                    Draw::CoveragePath(image) => images(image.image.data.id()),
                    Draw::SetMask(mask) => images(mask.image.data.id()),
                    Draw::SetCoverage(mask) => images(mask.image.data.id()),
                    Draw::Effect(effect, _) => effects(effect),
                    Draw::Layer(layer) => walk(&layer.scene, images, effects),
                    _ => {}
                }
            }
        }

        let mut expected_images = HashMap::new();
        let mut expected_effects = HashMap::new();
        walk(
            &prepared,
            &mut |image| *expected_images.entry(image).or_insert(0) += 1,
            &mut |effect| *expected_effects.entry(effect.id()).or_insert(0) += 1,
        );
        let mut images = HashMap::new();
        let mut effects = HashMap::new();
        prepared.visit_image_sources(&mut |image| *images.entry(image).or_insert(0) += 1);
        prepared.visit_effect_sources(&mut |effect| *effects.entry(effect.id()).or_insert(0) += 1);
        assert_eq!(images, expected_images);
        assert!(
            images.len() >= 3,
            "includes a bitmap, a replayed clip mask, and painted coverage"
        );
        assert_eq!(effects, expected_effects);
        assert_eq!(effects.get(&id), Some(&2));
    }
}
