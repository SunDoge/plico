use kurbo::{Affine, Rect, RoundedRect};
use peniko::{Color, Fill};
use plico_renderer::{FrameSource, Scene};
use plico_wgpu::{Quad, Renderer};

const CLIP_RECT: [f32; 4] = [31.25, 27.5, 961.25, 664.75];
const CLIP_RADIUS: f32 = 42.;
const FILL: [f32; 4] = [35. / 255., 110. / 255., 225. / 255., 220. / 255.];

fn clipped_scene() -> Scene {
    clipped_scene_at(0.)
}

fn clipped_scene_at(offset: f64) -> Scene {
    let mut scene = Scene::new();
    let clip = RoundedRect::from_rect(
        Rect::new(
            CLIP_RECT[0] as f64 + offset,
            CLIP_RECT[1] as f64,
            (CLIP_RECT[0] + CLIP_RECT[2]) as f64 - offset,
            (CLIP_RECT[1] + CLIP_RECT[3]) as f64,
        ),
        CLIP_RADIUS as f64,
    );
    scene.push_clip_layer(Affine::IDENTITY, &clip);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(35, 110, 225, 220),
        None,
        &Rect::new(0., 0., 1024., 720.),
    );
    scene.pop_layer();
    scene
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn leaf_rounded_clip_matches_direct_geometry_without_a_mask() {
    let scene = clipped_scene();
    let mut analytic = pollster::block_on(Renderer::new()).unwrap();
    let mut masked = pollster::block_on(Renderer::new()).unwrap();
    masked.force_no_analytic_clip_reduction(true);

    let actual = analytic
        .render_scene(&scene, [1024, 720], [0.03, 0.04, 0.06, 1.], false)
        .unwrap();
    let prepared = analytic.prepare_scene(&scene, [1024, 720]).unwrap();
    let draws = prepared.draws();
    let replayed = analytic
        .render_items(&draws, [1024, 720], [0.03, 0.04, 0.06, 1.], 0.)
        .unwrap();
    let masked_pixels = masked
        .render_scene(&scene, [1024, 720], [0.03, 0.04, 0.06, 1.], false)
        .unwrap();
    let mut direct = pollster::block_on(Renderer::new()).unwrap();
    let mut quad = Quad::new(CLIP_RECT, FILL);
    quad.radii = [CLIP_RADIUS; 4];
    let expected = direct
        .render(&[quad], [1024, 720], [0.03, 0.04, 0.06, 1.], 0.)
        .unwrap();

    let differences = actual
        .iter()
        .zip(&expected)
        .enumerate()
        .filter_map(|(index, (&actual, &expected))| {
            (actual != expected).then_some((index, actual, expected))
        })
        .collect::<Vec<_>>();
    assert!(
        differences.is_empty(),
        "{} differing bytes, first {:?}",
        differences.len(),
        &differences[..differences.len().min(16)]
    );
    assert_eq!(
        replayed, expected,
        "public prepared draw replay lost its clip"
    );
    assert_ne!(
        masked_pixels, expected,
        "legacy mask path unexpectedly retained the double-AA edge"
    );
    assert_eq!(analytic.batch_stats().analytic_clip_draws, 1);
    assert_eq!(masked.batch_stats().analytic_clip_draws, 0);
    assert_eq!(analytic.raster_cache_stats()[0], (0, 0));
    assert!(masked.raster_cache_stats()[0].0 > 0);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn nested_clip_keeps_the_existing_mask_path() {
    let mut scene = Scene::new();
    scene.push_clip_layer(
        Affine::IDENTITY,
        &RoundedRect::from_rect(Rect::new(8., 8., 120., 88.), 18.),
    );
    scene.push_clip_layer(Affine::IDENTITY, &Rect::new(16., 12., 112., 80.));
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::WHITE,
        None,
        &Rect::new(0., 0., 128., 96.),
    );
    scene.pop_layer();
    scene.pop_layer();

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    renderer
        .render_scene(&scene, [128, 96], [0.; 4], false)
        .unwrap();
    assert_eq!(renderer.batch_stats().analytic_clip_draws, 0);
    assert!(renderer.raster_cache_stats()[0].0 > 0);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn translating_a_continuous_clip_reuses_its_raster() {
    use plico_renderer::{PaintCommand, TextContext, corner_shape::corner_shape};
    use plico_tree::prelude::*;

    struct Panel(f32);
    impl TreeView for Panel {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                column()
                    .absolute(self.0, 8.)
                    .size(64., 48.)
                    .radius(12.)
                    .clip(true)
                    .show(ui, |ui| {
                        box_()
                            .size(64., 48.)
                            .background(Color::Literal(0x3366cc))
                            .show(ui);
                    });
            });
        }
    }

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    // Exercise the fallback cache at the original size even when the
    // default renderer can represent this scope without a raster.
    renderer.force_no_analytic_clip_reduction(true);
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    for scale in [1.25, 1.5] {
        renderer.trim_raster_cache();
        let mut source = TreeSource::new(Panel(8.));
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let size = [(160. * scale) as u32, (80. * scale) as u32];
        for left in [8., 24., 44., -12.] {
            source.update(|panel| panel.0 = left as f32);
            source
                .render_frame(&mut scene, &mut text, (160, 80), scale)
                .unwrap();
            let mut original = scene.flattened();
            let PaintCommand::PushClip { transform, clip } = original
                .commands
                .iter_mut()
                .find(|command| {
                    matches!(command, PaintCommand::PushClip { clip, .. } if clip.primitive().is_none())
                })
                .expect("continuous panel clip")
            else {
                unreachable!();
            };
            *transform = Affine::scale(scale);
            *clip = corner_shape(
                Rect::new(left, 8., left + 64., 56.),
                plico_renderer::style::CornerRadii::uniform(12.),
                1.,
            );
            let actual = renderer.render_scene(&scene, size, [1.; 4], true).unwrap();
            let expected = reference
                .render_scene(&original, size, [1.; 4], false)
                .unwrap();
            assert!(actual == expected, "scale {scale}, left {left}");
            if left >= 0. {
                assert_eq!(renderer.raster_cache_stats()[0].0, 1);
            }
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn translating_a_continuous_border_reuses_its_raster() {
    use plico_renderer::{
        PaintCommand, TextContext, corner_shape::corner_shape, style::CornerRadii,
    };
    use plico_tree::prelude::*;

    struct Border(f32);
    impl TreeView for Border {
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().show(ui, |ui| {
                // Keep the short side on the raster path for compact controls.
                box_()
                    .absolute(self.0, 8.)
                    .size(64., 28.)
                    .radius(12.)
                    .border(1., Color::Literal(0x3366cc))
                    .show(ui);
            });
        }
    }

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let radii = CornerRadii::uniform(12.);
    for scale in [1.25_f64, 1.5] {
        renderer.trim_raster_cache();
        let mut source = TreeSource::new(Border(8.));
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let size = [(160. * scale) as u32, (80. * scale) as u32];
        let width = f64::from((scale.round() / scale) as f32);
        for left in [8., 24., 44., -12.] {
            source.update(|border| border.0 = left as f32);
            source
                .render_frame(&mut scene, &mut text, (160, 80), scale)
                .unwrap();
            let rect = Rect::new(left, 8., left + 64., 36.);
            let mut ring = corner_shape(rect, radii, 1.).into_bez_path();
            let inner = corner_shape(rect.inset(-width), radii.inset(width as f32), 1.);
            ring.extend(inner.into_bez_path().elements().iter().copied());
            let mut original = scene.flattened();
            let PaintCommand::Fill {
                transform, shape, ..
            } = original
                .commands
                .iter_mut()
                .find(|command| {
                    matches!(
                        command,
                        PaintCommand::Fill {
                            fill: Fill::EvenOdd,
                            ..
                        }
                    )
                })
                .expect("continuous border ring")
            else {
                unreachable!();
            };
            *transform = Affine::scale(scale);
            *shape = ring.into();
            let actual = renderer.render_scene(&scene, size, [1.; 4], true).unwrap();
            let expected = reference
                .render_scene(&original, size, [1.; 4], false)
                .unwrap();
            assert!(actual == expected, "scale {scale}, left {left}");
            if left >= 0. {
                assert_eq!(renderer.raster_cache_stats()[0].0, 1);
            }
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn rounded_clip_never_becomes_a_rectangular_occluder() {
    let mut scene = Scene::new();
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(220, 30, 40),
        None,
        &Rect::new(0., 0., 96., 72.),
    );
    scene.push_clip_layer(
        Affine::IDENTITY,
        &RoundedRect::from_rect(Rect::new(8., 8., 88., 64.), 24.),
    );
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgb8(20, 80, 230),
        None,
        &Rect::new(0., 0., 96., 72.),
    );
    scene.pop_layer();

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let pixels = renderer
        .render_scene(&scene, [96, 72], [0.; 4], false)
        .unwrap();
    assert_eq!(&pixels[..4], &[220, 30, 40, 255]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 0);
    assert_eq!(renderer.batch_stats().analytic_clip_draws, 1);
}

#[test]
#[ignore = "manual GPU profile"]
fn profile_leaf_rounded_clip() {
    fn median(values: &mut [f64]) -> f64 {
        values.sort_by(f64::total_cmp);
        let middle = values.len() / 2;
        if values.len().is_multiple_of(2) {
            (values[middle - 1] + values[middle]) * 0.5
        } else {
            values[middle]
        }
    }

    let scene = clipped_scene();
    let mut analytic = pollster::block_on(Renderer::new()).unwrap();
    let mut masked = pollster::block_on(Renderer::new()).unwrap();
    masked.force_no_analytic_clip_reduction(true);
    let mut analytic_gpu = Vec::new();
    let mut masked_gpu = Vec::new();
    let mut analytic_wall = Vec::new();
    let mut masked_wall = Vec::new();
    for sample in 0..80 {
        let (renderer, gpu, wall) = if sample % 2 == 0 {
            (&mut masked, &mut masked_gpu, &mut masked_wall)
        } else {
            (&mut analytic, &mut analytic_gpu, &mut analytic_wall)
        };
        let started = std::time::Instant::now();
        renderer
            .render_scene(&scene, [1024, 720], [0.03, 0.04, 0.06, 1.], false)
            .unwrap();
        if sample >= 20 {
            wall.push(started.elapsed().as_secs_f64() * 1e3);
            gpu.extend(renderer.frame_budget().gpu_ms);
        }
    }
    eprintln!(
        "rounded clip masked_wall_ms={:.3} analytic_wall_ms={:.3} masked_gpu_ms={} analytic_gpu_ms={}",
        median(&mut masked_wall),
        median(&mut analytic_wall),
        if masked_gpu.is_empty() {
            "n/a".into()
        } else {
            format!("{:.3}", median(&mut masked_gpu))
        },
        if analytic_gpu.is_empty() {
            "n/a".into()
        } else {
            format!("{:.3}", median(&mut analytic_gpu))
        },
    );

    let mut analytic_prepare = Vec::new();
    let mut masked_prepare = Vec::new();
    for sample in 0..60 {
        let scene = clipped_scene_at(sample as f64 * 0.137);
        let measure = |renderer: &mut Renderer, samples: &mut Vec<f64>| {
            let started = std::time::Instant::now();
            renderer.prepare_scene(&scene, [1024, 720]).unwrap();
            samples.push(started.elapsed().as_secs_f64() * 1e3);
        };
        if sample % 2 == 0 {
            measure(&mut masked, &mut masked_prepare);
            measure(&mut analytic, &mut analytic_prepare);
        } else {
            measure(&mut analytic, &mut analytic_prepare);
            measure(&mut masked, &mut masked_prepare);
        }
    }
    eprintln!(
        "dynamic rounded clip masked_prepare_ms={:.3} analytic_prepare_ms={:.3}",
        median(&mut masked_prepare),
        median(&mut analytic_prepare),
    );
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn incremental_repaint_preserves_a_fractionally_cropped_continuous_clip() {
    use plico_renderer::style::CornerRadii;

    let size = [280, 180];
    let background = [0.1, 0.2, 0.3, 1.];
    let mut incremental = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    let mut partial_frames = 0;
    for x in [12., 27.5, 45.25, 27.5, 12.] {
        let mut scene = Scene::new();
        scene.push_box_clip(
            Affine::IDENTITY,
            Rect::new(12., 12., 170., 148.),
            CornerRadii::uniform(18.),
            1.,
        );
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(19.25, 0., 200., 180.));
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            Color::from_rgba8(230, 130, 15, 195),
            None,
            &Rect::new(x, 8., x + 34., 39.),
        );
        scene.pop_layer();
        scene.pop_layer();

        let actual = incremental
            .render_scene(&scene, size, background, true)
            .unwrap();
        let expected = full.render_scene(&scene, size, background, false).unwrap();
        assert!(incremental.batch_stats().analytic_clip_draws > 0);
        let damage = incremental.scene_damage_coverage(size);
        if damage > 0. && damage < 1. {
            partial_frames += 1;
        }
        let (actual_pixels, []) = actual.as_chunks::<4>() else {
            panic!("incomplete RGBA8 pixel in incremental render");
        };
        let (expected_pixels, []) = expected.as_chunks::<4>() else {
            panic!("incomplete RGBA8 pixel in full render");
        };
        assert_eq!(actual_pixels.len(), expected_pixels.len());
        let difference = actual_pixels
            .iter()
            .zip(expected_pixels)
            .position(|(actual, expected)| actual != expected);
        assert_eq!(difference, None, "quad x={x}, damage={damage}");
    }
    assert!(partial_frames >= 3);
}
