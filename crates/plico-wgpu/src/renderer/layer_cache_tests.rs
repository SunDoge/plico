use super::*;

#[test]
#[ignore = "requires a working wgpu adapter"]
fn inserted_layer_preserves_the_later_layers_submitted_texture() {
    use kurbo::{Affine, Rect};
    use plico_renderer::{
        PaintScene, Scene,
        filter::{BlurEdge, GaussianBlur},
    };

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    oracle.force_layer_repaint = true;
    let size = [128, 64];
    let bg = [0.12, 0.09, 0.06, 1.];
    let frame = |inserted| {
        let mut scene = Scene::new();
        let blur = GaussianBlur {
            sigma: 2.,
            edge: BlurEdge::Transparent,
        }
        .into_filter()
        .into();
        for (visible, x, color) in [
            (inserted, 16., peniko::Color::from_rgb8(36, 75, 200)),
            (true, 72., peniko::Color::from_rgb8(205, 72, 16)),
        ] {
            if visible {
                let bounds = Rect::new(x, 16., x + 20., 40.);
                scene.push_layer(
                    peniko::Compose::SrcOver,
                    0.7,
                    Affine::IDENTITY,
                    &bounds.inset(8.),
                    Some(std::sync::Arc::clone(&blur)),
                    None,
                );
                scene.fill(
                    peniko::Fill::NonZero,
                    Affine::IDENTITY,
                    color,
                    None,
                    &bounds,
                );
                scene.pop_layer();
            }
        }
        scene
    };
    renderer
        .render_scene(&frame(false), size, bg, false)
        .unwrap();
    assert_eq!(renderer.batch_stats().layer_color_passes, 1);
    let changed = frame(true);
    let actual = renderer.render_scene(&changed, size, bg, false).unwrap();
    let expected = oracle.render_scene(&changed, size, bg, false).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(renderer.batch_stats().layer_color_passes, 1);
    assert_eq!(renderer.layer_pool_stats().entries, 2);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn isolated_layer_reuses_only_submitted_rasters() {
    use kurbo::{Affine, Rect};
    use plico_renderer::{
        PaintScene, Scene,
        filter::{BlurEdge, GaussianBlur},
    };

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    oracle.force_layer_repaint = true;
    let size = [96, 64];
    let bg = [0.12, 0.09, 0.06, 1.];
    let frame = |opacity, sigma, x| {
        let mut scene = Scene::new();
        scene.push_layer(
            peniko::Compose::SrcOver,
            opacity,
            Affine::IDENTITY,
            &Rect::new(8., 6., 88., 58.),
            Some(
                GaussianBlur {
                    sigma,
                    edge: BlurEdge::Transparent,
                }
                .into_filter()
                .into(),
            ),
            None,
        );
        scene.fill(
            peniko::Fill::NonZero,
            Affine::IDENTITY,
            peniko::Color::from_rgb8(205, 72, 16),
            None,
            &Rect::new(x, 20., x + 29., 43.),
        );
        scene.pop_layer();
        scene
    };

    let initial = frame(0.5, 2., 20.);
    let discarded = renderer
        .plan_scene_frame(&initial, size, bg, false)
        .unwrap();
    drop(renderer.encode_scene_plan(discarded).unwrap());
    assert_eq!(renderer.batch_stats().layer_color_passes, 1);

    for (index, (scene, reuse)) in [
        (initial, false),
        (frame(0.7, 2., 20.), true),
        (frame(0.8, 3., 20.), false),
        (frame(0.6, 3., 20.), true),
        (frame(0.6, 3., 24.), false),
        (frame(0.7, 3., 24.), true),
    ]
    .into_iter()
    .enumerate()
    {
        let actual = renderer.render_scene(&scene, size, bg, false).unwrap();
        let expected = oracle.render_scene(&scene, size, bg, false).unwrap();
        assert_eq!(actual, expected, "frame {index}");
        assert_eq!(
            renderer.batch_stats().layer_color_passes,
            u64::from(!reuse),
            "frame {index}"
        );
        assert_eq!(
            renderer.batch_stats().foreground_filter_pixels == 0,
            reuse,
            "frame {index}"
        );
    }

    renderer.trim_layer_pool();
    let scene = frame(0.7, 3., 24.);
    let actual = renderer.render_scene(&scene, size, bg, false).unwrap();
    assert_eq!(
        actual,
        oracle.render_scene(&scene, size, bg, false).unwrap()
    );
    assert_eq!(renderer.batch_stats().layer_color_passes, 1);
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn prepared_layer_versions_survive_a_busy_frame() {
    use kurbo::{Affine, Rect};
    use plico_renderer::{
        PaintScene, Scene,
        filter::{BlurEdge, GaussianBlur},
    };

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut oracle = pollster::block_on(Renderer::new()).unwrap();
    oracle.force_layer_repaint = true;
    let size = [256, 64];
    let bg = [0.12, 0.09, 0.06, 1.];
    let frame = |opacity, moving, first_column| {
        let mut scene = Scene::new();
        for offset in 0..7 {
            let column = (first_column + offset) % 7;
            let x = 4. + f64::from(column) * 36.;
            let clip = Rect::new(x, 8., x + 30., 56.);
            scene.push_layer(
                peniko::Compose::SrcOver,
                opacity,
                Affine::IDENTITY,
                &clip,
                Some(
                    GaussianBlur {
                        sigma: 2.,
                        edge: BlurEdge::Transparent,
                    }
                    .into_filter()
                    .into(),
                ),
                None,
            );
            let y = if column == 3 { moving } else { 17. };
            scene.fill(
                peniko::Fill::NonZero,
                Affine::IDENTITY,
                peniko::Color::from_rgb8(205, 72, 16),
                None,
                &Rect::new(x + 6., y, x + 23., y + 24.),
            );
            scene.pop_layer();
        }
        scene
    };
    for (index, (scene, expected_passes, expected_preparations, expected_hits)) in [
        (frame(0.5, 17., 0), 7, 8, 0),
        (frame(0.7, 17., 0), 0, 1, 7),
        (frame(0.8, 19., 0), 1, 2, 6),
        (frame(0.6, 19., 0), 0, 1, 7),
        (frame(0.6, 19., 3), 0, 1, 7),
    ]
    .into_iter()
    .enumerate()
    {
        if index == 2 {
            // This frame stages the moved child, then fails before publishing.
            let mut rejected = frame(0.9, 19., 0);
            rejected.push_layer(
                peniko::Compose::SrcOver,
                f32::NAN,
                Affine::IDENTITY,
                &Rect::new(0., 0., 10., 10.),
                None,
                None,
            );
            rejected.pop_layer();
            assert!(renderer.prepare_scene(&rejected, size).is_err());
        }
        let before = renderer.scene_prepare_stats();
        let actual = renderer.render_scene(&scene, size, bg, false).unwrap();
        let after = renderer.scene_prepare_stats();
        oracle.trim_raster_cache();
        let expected = oracle.render_scene(&scene, size, bg, false).unwrap();
        assert_eq!(actual, expected, "frame {index}");
        assert_eq!(
            (after.0 - before.0, after.1 - before.1),
            (expected_preparations, expected_hits),
            "frame {index}"
        );
        assert_eq!(
            renderer.batch_stats().layer_color_passes,
            expected_passes,
            "frame {index}"
        );
    }
}
