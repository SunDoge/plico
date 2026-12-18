//! Shared window and offscreen fragment replay contracts.
use super::*;
use peniko::{Blob, Color, Fill, ImageAlphaType, ImageData, ImageFormat};
use plico_renderer::{ShaderEffectId, ShaderEffectSource, paragraph::ParagraphRequest};
use std::rc::Rc;
use std::sync::Arc;

fn label(value: &str) -> Scene {
    let mut scene = Scene::new();
    scene.draw_paragraph(
        Arc::new(ParagraphRequest::new(value, 14.)),
        Affine::translate((8., 10.)),
    );
    scene
}

fn image(color: [u8; 4]) -> Scene {
    let mut scene = Scene::new();
    let image = ImageData {
        data: Blob::new(Arc::new(color.to_vec())),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
        width: 1,
        height: 1,
    };
    scene.draw_image(
        (&image).into(),
        Affine::translate((16., 12.)) * Affine::scale(36.),
    );
    scene
}

fn layer(alpha: f32) -> Scene {
    let mut scene = Scene::new();
    scene.push_layer(
        peniko::BlendMode::default(),
        alpha,
        Affine::IDENTITY,
        &Rect::new(0., 0., 300., 120.),
        None,
    );
    for i in 0..512 {
        let x = (i % 32) as f64 * 9.;
        let y = (i / 32) as f64 * 7.;
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::WHITE,
            None,
            &Rect::new(x, y, x + 10., y + 5.),
        );
    }
    scene.pop_layer();
    scene
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn overlapping_resources_invalidate_independently() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    let size = [320, 160];
    let bg = [0.1, 0.2, 0.3, 1.];

    let shader = ShaderEffectSource::with_backdrop(
        "fn plico_effect(uv: vec2f) -> vec4f { return plico_backdrop_at(uv).bgra; }",
        true,
    )
    .unwrap();
    let mut text = plico_renderer::TextContext::new();
    let mut paint = plico_renderer::widget::PaintContext::new(40., 40., 1., &mut text);
    paint.draw_shader_effect(ShaderEffectId::new(), shader, 0., [].into());
    let glass = panel(paint.finish());
    let mut sources = [
        panel(image([255, 0, 0, 255])),
        panel(label("Long label")),
        layer(0.5),
        glass,
    ];
    let mut offset = Affine::IDENTITY;
    let mut previous: Option<Rc<PreparedScene>> = None;
    for step in 0..14 {
        match step {
            4 => sources[1] = panel(label("B")),
            5 => sources[0] = panel(image([0, 255, 0, 255])),
            6 => sources[2] = layer(0.25),
            7 => offset = Affine::translate((32., 20.)),
            10 => renderer.trim_frame_target(),
            _ => {}
        }
        let mut group = Scene::new();
        for (i, source) in sources.iter().enumerate() {
            group.append_cached_scene(
                source.clone(),
                if i == 0 { offset } else { Affine::IDENTITY },
            );
        }
        let mut root = Scene::new();
        root.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgb8(19 * step, 30, 100),
            None,
            &Rect::new(3., 3., 15., 15.),
        );
        root.append_cached_scene(group, Affine::translate((2., 2.)));
        let prepared = renderer
            .prepare_scene_frame(&root, size, bg)
            .unwrap()
            .prepared;
        if step == 3 || step == 4 {
            let prior = previous.as_ref().unwrap();
            assert_eq!(prior.replay_runs.len(), 4);
            assert_eq!(prepared.replay_runs.len(), if step == 3 { 4 } else { 3 });
            for (i, run) in prior.replay_runs.iter().enumerate() {
                assert_eq!(
                    prepared
                        .replay_runs
                        .iter()
                        .any(|r| Rc::ptr_eq(&r.scene, &run.scene)),
                    step == 3 || i != 1
                );
            }
            assert!(prepared.reads_backdrop());
            assert!(!prepared.reusable_raster());
            assert_eq!(DrawSource::Prepared(&prepared).layers().count(), 1);
        }
        let actual = renderer.render_scene(&root, size, bg, true).unwrap();
        let expected = oracle
            .render_scene(&root.flattened(), size, bg, false)
            .unwrap();
        assert!(actual == expected, "mismatch at step {step}");
        previous = Some(prepared);
    }
}

fn panel(child: Scene) -> Scene {
    let mut group = Scene::new();
    for i in 0..16 {
        let x = 100. + i as f64;
        group.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::WHITE,
            None,
            &Rect::new(x, 60., x + 1., 62.),
        );
    }
    group.append_cached_scene(child, Affine::IDENTITY);
    group
}
