use super::*;
use crate::render_fixture::{RenderFixture, SceneFixture};

#[plico_test::gpu]
fn opacity_only_reuses_layer_with_unchanged_shader_uniforms() {
    use kurbo::Affine;
    use plico_renderer::{Scene, ShaderEffect, ShaderEffectId};

    let source = crate::render_fixture::effect_shader(
        "return vec4f(plico.resolution_time_scale.z, uv.x, 0., 1.);",
    );
    let id = ShaderEffectId::new();

    let frame = |opacity, time| {
        let effect = ShaderEffect::new(id, source.clone(), [48., 32.], 1., time, [].into());
        let mut scene = Scene::new();
        scene.push_layer(opacity);
        scene.draw_shader_effect(effect, Affine::translate((6., 8.)));
        scene.pop_layer();
        scene
    };

    let (mut renderer, mut oracle) = Renderer::test_pair();
    oracle.force_layer_repaint = true;
    for (opacity, time, passes) in [
        (0.5, 0.25, 1),
        (0.7, 0.25, 0),
        (0.7, 0.75, 1),
        (0.5, 0.75, 0),
    ] {
        let scene = frame(opacity, time);
        let actual = renderer.render_full(&scene, [64, 52]);
        let expected = oracle.render_full(&scene, [64, 52]);
        assert!(actual == expected, "opacity {opacity}, shader time {time}");
        assert_eq!(renderer.batch_stats().layer_color_passes, passes);
    }
}

#[plico_test::gpu]
fn idle_layer_sweep_keeps_the_current_panel_and_releases_wide_layers(mut renderer: Renderer) {
    use kurbo::Rect;
    use peniko::Color;
    use plico_renderer::{Scene, filter::GaussianBlur};

    let add_panel = |scene: &mut Scene, bounds: Rect, filter| {
        scene.push_clipped_layer(plico_renderer::Layer::new(0.7).blur(filter), &bounds);
        scene.fill_shape(Color::from_rgb8(44, 105, 191), &bounds.to_rounded_rect(4.));
        scene.pop_layer();
    };
    let mut wide = Scene::new();
    for row in 0..4 {
        let top = f64::from(row) * 88. + 8.;
        add_panel(&mut wide, Rect::new(8., top, 2224., top + 80.), None);
    }
    add_panel(&mut wide, Rect::new(8., 368., 80., 408.), None);
    add_panel(&mut wide, Rect::new(96., 368., 168., 408.), None);
    let mut small = Scene::new();
    add_panel(
        &mut small,
        Rect::new(8., 8., 80., 56.),
        Some(GaussianBlur::new(1.)),
    );

    let wide_size = [2240, 416];
    let small_size = [96, 64];
    let background = [0.; 4];
    let wide_pixels = renderer.render_against(&wide, wide_size, background);
    let small_pixels = renderer.render_against(&small, small_size, background);
    let warm = renderer.layer_pool_stats();
    assert_eq!(warm.entries, 6);
    assert!(renderer.layer_atlas.is_some());

    for _ in 2..240 {
        assert_eq!(
            renderer.render_against(&small, small_size, background),
            small_pixels
        );
    }
    assert_eq!(renderer.layer_pool_stats().entries, 6);
    for _ in 240..360 {
        assert_eq!(
            renderer.render_against(&small, small_size, background),
            small_pixels
        );
    }
    let swept = renderer.layer_pool_stats();
    assert_eq!(swept.allocations, warm.allocations);
    assert_eq!(swept.entries, 1);
    assert!(renderer.layer_atlas.is_none());
    assert_eq!(renderer.batch_stats().layer_color_passes, 0);
    eprintln!(
        "layer pool retained bytes before={} after={}",
        warm.retained_bytes, swept.retained_bytes
    );

    assert_eq!(
        renderer.render_against(&wide, wide_size, background),
        wide_pixels
    );
    assert_eq!(renderer.batch_stats().layer_color_passes, 5);
}

#[plico_test::gpu]
fn translated_standalone_layers_reserve_later_texture_hits() {
    use kurbo::Rect;
    use peniko::Color;
    use plico_renderer::Scene;

    let size = [2240, 128];
    let bg = [0.; 4];
    let frame = |offset, recolor| {
        let mut scene = Scene::new();
        for index in 0..2 {
            let y = 12. + f64::from(index) * 48. + offset;
            let bounds = Rect::new(8., y, 2216., y + 40.);
            scene.push_clipped_layer(0.75, &bounds);
            scene.fill_shape(Color::WHITE, &bounds.to_rounded_rect(5.));
            let red = if index == 0 && recolor { 210 } else { 40 };
            scene.fill_rect(
                Color::from_rgb8(red, 126, 58 + index * 64),
                [2180., y + 7., 2206., y + 30.],
            );
            scene.pop_layer();
        }
        scene
    };
    let (mut renderer, mut oracle) = Renderer::test_pair();
    oracle.force_layer_repaint = true;
    for (offset, recolor, passes, entries) in [
        (0., false, 2, 2),
        (1., false, 0, 2),
        (2., true, 1, 2),
        (3., true, 0, 2),
        (3.25, true, 2, 4),
        (4.25, true, 0, 4),
        (4.5, true, 2, 6),
        (4.75, true, 0, 6),
        (5.25, true, 0, 6),
    ] {
        let scene = frame(offset, recolor);
        if offset == 2. {
            let plan = renderer.plan_scene_frame(&scene, size, bg, false).unwrap();
            drop(renderer.encode_scene_plan(plan).unwrap());
            assert_eq!(renderer.batch_stats().layer_color_passes, passes);
        }
        let actual = renderer.render_against(&scene, size, bg);
        let expected = oracle.render_against(&scene, size, bg);
        assert!(actual == expected, "offset {offset}");
        assert_eq!(
            renderer.batch_stats().layer_color_passes,
            passes,
            "offset {offset}"
        );
        assert!(renderer.layer_atlas.is_none());
        assert_eq!(renderer.layer_pool_stats().entries, entries);
    }
}

#[plico_test::gpu]
fn inserted_layer_preserves_the_later_layers_submitted_texture() {
    use kurbo::Rect;
    use plico_renderer::{Scene, filter::GaussianBlur};

    let (mut renderer, mut oracle) = Renderer::test_pair();
    oracle.force_layer_repaint = true;
    let size = [128, 64];
    let bg = [0.12, 0.09, 0.06, 1.];
    let frame = |inserted| {
        let mut scene = Scene::new();
        let blur = GaussianBlur::new(2.);
        for (visible, x, color) in [
            (inserted, 16., peniko::Color::from_rgb8(36, 75, 200)),
            (true, 72., peniko::Color::from_rgb8(205, 72, 16)),
        ] {
            if visible {
                let bounds = Rect::new(x, 16., x + 20., 40.);
                scene.push_clipped_layer(
                    plico_renderer::Layer::new(0.7).blur(blur),
                    &bounds.inset(8.),
                );
                scene.fill_shape(color, &bounds);
                scene.pop_layer();
            }
        }
        scene
    };
    renderer.render_against(&frame(false), size, bg);
    assert_eq!(renderer.batch_stats().layer_color_passes, 1);
    let changed = frame(true);
    let actual = renderer.render_against(&changed, size, bg);
    let expected = oracle.render_against(&changed, size, bg);
    assert_eq!(actual, expected);
    assert_eq!(renderer.batch_stats().layer_color_passes, 1);
    assert_eq!(renderer.layer_pool_stats().entries, 2);
}

#[plico_test::gpu]
fn isolated_layer_reuses_only_submitted_rasters() {
    use kurbo::Rect;
    use plico_renderer::{Scene, filter::GaussianBlur};

    let (mut renderer, mut oracle) = Renderer::test_pair();
    oracle.force_layer_repaint = true;
    let size = [96, 64];
    let bg = [0.12, 0.09, 0.06, 1.];
    let frame = |opacity, sigma, x| {
        let mut scene = Scene::new();
        scene.push_clipped_layer(
            plico_renderer::Layer::new(opacity).blur(GaussianBlur::new(sigma)),
            &Rect::new(8., 6., 88., 58.),
        );
        scene.fill_rgb([205, 72, 16], [x, 20., x + 29., 43.]);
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
        let actual = renderer.render_against(&scene, size, bg);
        let expected = oracle.render_against(&scene, size, bg);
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
    let actual = renderer.render_against(&scene, size, bg);
    assert_eq!(actual, oracle.render_against(&scene, size, bg));
    assert_eq!(renderer.batch_stats().layer_color_passes, 1);
}

#[plico_test::gpu]
fn prepared_layer_versions_survive_a_busy_frame() {
    use kurbo::Rect;
    use plico_renderer::{Scene, filter::GaussianBlur};

    let (mut renderer, mut oracle) = Renderer::test_pair();
    oracle.force_layer_repaint = true;
    let size = [256, 64];
    let bg = [0.12, 0.09, 0.06, 1.];
    let frame = |opacity, moving, first_column| {
        let mut scene = Scene::new();
        for offset in 0..7 {
            let column = (first_column + offset) % 7;
            let x = 4. + f64::from(column) * 36.;
            let clip = Rect::new(x, 8., x + 30., 56.);
            scene.push_clipped_layer(
                plico_renderer::Layer::new(opacity).blur(GaussianBlur::new(2.)),
                &clip,
            );
            let y = if column == 3 { moving } else { 17. };
            scene.fill_rgb([205, 72, 16], [x + 6., y, x + 23., y + 24.]);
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
            rejected.push_clipped_layer(f32::NAN, &Rect::new(0., 0., 10., 10.));
            rejected.pop_layer();
            assert!(renderer.prepare_scene(&rejected, size).is_err());
        }
        let before = renderer.scene_prepare_stats();
        let actual = renderer.render_against(&scene, size, bg);
        let after = renderer.scene_prepare_stats();
        oracle.trim_raster_cache();
        let expected = oracle.render_against(&scene, size, bg);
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
