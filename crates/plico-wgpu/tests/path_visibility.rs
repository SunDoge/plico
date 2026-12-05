use kurbo::{Affine, BezPath, Point, Rect, Shape, Stroke};
use peniko::{Color, Fill, Gradient};
use plico_renderer::Scene;
use plico_wgpu::Renderer;
use std::time::Instant;

fn path(offset: f64) -> BezPath {
    let mut path = BezPath::new();
    path.move_to((1., 2.));
    path.curve_to((1., -1.), (24., 7. + offset), (20., 16.));
    path.line_to((7., 22.));
    path.close_path();
    path
}

fn complex_path(scene: &mut Scene, kind: usize, shape: BezPath, transform: Affine) {
    let stops = [
        Color::from_rgb8(40, 110, 190),
        Color::from_rgb8(230, 62, 90),
    ];
    match kind {
        0 => scene.fill(
            Fill::NonZero,
            transform,
            &Gradient::new_linear((1., 2.), (20., 16.)).with_stops(stops),
            None,
            &shape,
        ),
        1 => scene.fill_reusable_path(
            transform * Affine::rotate(0.2),
            shape,
            &Gradient::new_sweep(Point::ZERO, 0., std::f32::consts::TAU).with_stops(stops),
            None,
        ),
        _ => scene.stroke(
            &Stroke::new(2.).with_dashes(0.5, [4., 3.]),
            transform,
            Color::WHITE,
            None,
            &shape,
        ),
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn clipped_gradients_and_dashes_only_rasterize_when_visible() {
    let size = [256, 40];
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    for (scroll, entries) in [(0., 0), (60., 1), (124., 2), (188., 3), (0., 3)] {
        let mut content = Scene::new();
        for kind in 0..3 {
            let transform = Affine::translate((64. + kind as f64 * 64. - scroll, 9.5));
            complex_path(&mut content, kind, path(1.25), transform);
        }
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 32., 40.));
        scene.append_cached_scene(content.clone(), Affine::IDENTITY);
        scene.pop_layer();
        let actual = partial.render_scene(&scene, size, [0.; 4], true).unwrap();
        let mut expected = full.render_scene(&content, size, [0.; 4], false).unwrap();
        for row in expected.as_chunks_mut::<{ 256 * 4 }>().0 {
            row[32 * 4..].fill(0);
        }
        assert_eq!(actual, expected, "scroll={scroll}");
        assert_eq!(actual.iter().any(|&pixel| pixel != 0), scroll != 0.);
        assert_eq!(
            partial.raster_cache_stats()[0].0,
            entries,
            "scroll={scroll}"
        );
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn hidden_paths_still_validate_gradient_transforms_and_dash_patterns() {
    let shape = path(1.25);
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let transform = Affine::translate((64., 8.));
    for paint in 0..3 {
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 32., 40.));
        match paint {
            0 => scene.fill(
                Fill::NonZero,
                transform,
                &Gradient::new_linear((0., 0.), (20., 16.))
                    .with_stops([Color::BLACK, Color::WHITE]),
                Some(Affine::scale(0.)),
                &shape,
            ),
            1 => scene.fill_reusable_path(
                transform * Affine::rotate(0.2),
                shape.clone(),
                &Gradient::new_sweep(Point::ZERO, 0., 0.).with_stops([Color::BLACK, Color::WHITE]),
                None,
            ),
            _ => scene.stroke(
                &Stroke::new(2.).with_dashes(0., [2., 3., 4.]),
                transform,
                Color::WHITE,
                None,
                &shape,
            ),
        }
        scene.pop_layer();
        assert!(
            renderer.prepare_scene(&scene, [128, 40]).is_err(),
            "paint={paint}"
        );
        assert_eq!(renderer.raster_cache_stats()[0].0, 0);
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn offscreen_paths_skip_raster_but_keep_drawing_padded_edges() {
    let first = path(1.25);
    let distant = path(2.75);
    let stroked = Rect::new(0., 0., 13., 18.).to_path(0.1);
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    for (scroll, entries) in [(0., 2), (92., 3), (-24., 3), (0., 3)] {
        let mut content = Scene::new();
        content.fill_reusable_path(
            Affine::translate((3.25 - scroll, 8.5)) * Affine::rotate(0.24),
            first.clone(),
            Color::from_rgb8(40, 110, 180),
            None,
        );
        content.stroke(
            &Stroke::new(9.).with_miter_limit(2.),
            Affine::translate((35.5 - scroll, 10.25)),
            Color::from_rgb8(220, 62, 90),
            None,
            &stroked,
        );
        content.fill(
            Fill::NonZero,
            Affine::translate((109.75 - scroll, 8.25)),
            Color::from_rgb8(90, 140, 66),
            None,
            &distant,
        );
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 32., 40.));
        scene.append_cached_scene(content.clone(), Affine::IDENTITY);
        scene.pop_layer();
        let actual = partial
            .render_scene(&scene, [112, 40], [0.; 4], true)
            .unwrap();
        let mut expected = reference
            .render_scene(&content, [112, 40], [0.; 4], false)
            .unwrap();
        for row in expected.as_chunks_mut::<{ 112 * 4 }>().0 {
            row[32 * 4..].fill(0);
        }
        assert_eq!(actual, expected, "scroll={scroll}");
        assert_eq!(
            partial.raster_cache_stats()[0].0,
            entries,
            "scroll={scroll}"
        );
        if scroll == 0. {
            assert_ne!(actual[(18 * 112 + 31) * 4 + 3], 0, "stroke reaches clip");
        }
    }
}

#[test]
#[ignore = "manual cold path preparation benchmark; requires a working wgpu adapter"]
fn profile_cold_path_list_clip() {
    let mut content = Scene::new();
    for i in 0..96 {
        let shape = path(f64::from(i) / 8.);
        let transform = Affine::translate((8.5, f64::from(i) * 40. + 3.));
        if i % 2 == 0 {
            content.fill_reusable_path(transform * Affine::rotate(0.24), shape, Color::WHITE, None);
        } else {
            content.stroke(&Stroke::new(2.), transform, Color::WHITE, None, &shape);
        }
    }
    profile_path_list(&content);
}

#[test]
#[ignore = "manual cold complex path preparation benchmark; requires a working wgpu adapter"]
fn profile_cold_complex_path_list_clip() {
    let mut content = Scene::new();
    for i in 0..96 {
        let transform = Affine::translate((8.5, i as f64 * 40. + 3.));
        complex_path(&mut content, i % 3, path(i as f64 / 8.), transform);
    }
    profile_path_list(&content);
}

fn profile_path_list(content: &Scene) {
    let scenes = [4096., 180.].map(|height| {
        let mut scene = Scene::new();
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(0., 0., 64., height));
        scene.append_cached_scene(content.clone(), Affine::IDENTITY);
        scene.pop_layer();
        scene
    });
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut samples = [Vec::new(), Vec::new()];
    for round in 0..40 {
        for step in 0..2 {
            let mode = (round % 2) ^ step;
            renderer.trim_raster_cache();
            let start = Instant::now();
            std::hint::black_box(renderer.prepare_scene(&scenes[mode], [64, 4096]).unwrap());
            samples[mode].push(start.elapsed());
            assert_eq!(renderer.raster_cache_stats()[0].0, [96, 5][mode]);
        }
    }
    samples
        .iter_mut()
        .for_each(|samples| samples.sort_unstable());
    eprintln!(
        "96 paths, full clip p50 {:.3?}; five visible, scroll clip p50 {:.3?}",
        samples[0][20], samples[1][20],
    );
}
