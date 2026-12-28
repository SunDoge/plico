use crate::prelude::*;
use plico_renderer::BoxContour;

use kurbo::RoundedRect;
use peniko::Fill;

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
    scene.push_clip(&clip);
    scene.fill_rgba([35, 110, 225, 220], [0., 0., 1024., 720.]);
    scene.pop_layer();
    scene
}

#[plico_test::gpu]
fn leaf_rounded_clip_matches_direct_geometry_without_a_mask() {
    let scene = clipped_scene();
    let (mut analytic, mut masked) = renderer_pair();
    masked.override_paths(|o| o.no_analytic_clip_reduction = true);

    let actual = analytic.render_against(&scene, [1024, 720], [0.03, 0.04, 0.06, 1.]);
    let prepared = analytic.prepare_scene(&scene, [1024, 720]).unwrap();
    let draws = prepared.draws();
    let replayed = analytic.render_draws(&draws, [1024, 720], [0.03, 0.04, 0.06, 1.]);
    let masked_pixels = masked.render_against(&scene, [1024, 720], [0.03, 0.04, 0.06, 1.]);
    let mut direct = crate::render_fixture::fresh_renderer();
    let mut quad = Quad::new(CLIP_RECT, FILL);
    quad.radii = [CLIP_RADIUS; 4];
    let expected = direct
        .render(&[quad], [1024, 720], [0.03, 0.04, 0.06, 1.], 0.)
        .unwrap();

    assert_pixels!(actual, expected, 0, "rounded clip");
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

#[plico_test::gpu]
fn nested_clip_keeps_the_existing_mask_path(mut renderer: Renderer) {
    let mut scene = Scene::new();
    scene.push_clip(&RoundedRect::from_rect(Rect::new(8., 8., 120., 88.), 18.));
    scene.clip_rect([16., 12., 112., 80.]);
    scene.fill_rect(Color::WHITE, [0., 0., 128., 96.]);
    scene.pop_layer();
    scene.pop_layer();

    renderer.render_full(&scene, [128, 96]);
    assert_eq!(renderer.batch_stats().analytic_clip_draws, 0);
    assert!(renderer.raster_cache_stats()[0].0 > 0);
}

fn verify_translated_raster(
    mut renderer: Renderer,
    view: fn(&mut f32, &mut plico_tree::Ui<'_>),
    restore_geometry: fn(&mut Scene, f64, f64),
) {
    use plico_tree::{TreeSource, testing::TestState};

    let mut reference = crate::render_fixture::fresh_renderer();
    for scale in [1.25, 1.5] {
        renderer.trim_raster_cache();
        let mut source = TreeSource::new(TestState::new(8., view));
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        let size = [(160. * scale) as u32, (80. * scale) as u32];
        for left in [8., 24., 44., -12.] {
            source.update(|panel| panel.model = left as f32);
            draw_frame(&mut source, &mut scene, &mut text, (160, 80), scale);
            let mut original = scene.flattened();
            restore_geometry(&mut original, left, scale);
            let actual = renderer.render_on_white(&scene, size, true);
            let expected = reference.render_on_white(&original, size, false);
            assert!(actual == expected, "scale {scale}, left {left}");
            if left >= 0. {
                assert_eq!(renderer.raster_cache_stats()[0].0, 1);
            }
        }
    }
}

#[plico_test::gpu]
fn translating_a_continuous_clip_reuses_its_raster(mut renderer: Renderer) {
    use plico_renderer::{corner_shape::corner_shape, style::CornerRadii};
    use plico_tree::prelude::*;

    // Exercise the fallback cache at the original size even when the
    // default renderer can represent this scope without a raster.
    renderer.override_paths(|o| o.no_analytic_clip_reduction = true);
    verify_translated_raster(
        renderer,
        |left, ui| {
            let face = box_().size(64., 48.).background(Color::Literal(0x3366cc));
            column()
                .child(
                    column()
                        .absolute(*left, 8.)
                        .size(64., 48.)
                        .radius(12.)
                        .clip(true)
                        .child(face),
                )
                .show(ui);
        },
        |scene, left, scale| {
            let (matrix, clip) = scene
                .commands
                .iter_mut()
                .find_map(|command| match command {
                    PaintCommand::PushClip { transform, clip } if clip.primitive().is_none() => {
                        Some((transform, clip))
                    }
                    _ => None,
                })
                .expect("continuous panel clip");
            *matrix = Affine::scale(scale);
            *clip = corner_shape(
                Rect::new(left, 8., left + 64., 56.),
                CornerRadii::uniform(12.),
                1.,
            );
        },
    );
}

#[plico_test::gpu]
fn translating_a_continuous_border_reuses_its_raster(renderer: Renderer) {
    use plico_renderer::{corner_shape::corner_shape, style::CornerRadii};
    use plico_tree::prelude::*;

    verify_translated_raster(
        renderer,
        |left, ui| {
            // Keep the short side on the raster path for compact controls.
            let face = box_()
                .absolute(*left, 8.)
                .size(64., 28.)
                .radius(12.)
                .border(1., Color::Literal(0x3366cc));
            column().child(face).show(ui);
        },
        |scene, left, scale| {
            let radii = CornerRadii::uniform(12.);
            let width = f64::from((scale.round() / scale) as f32);
            let rect = Rect::new(left, 8., left + 64., 36.);
            let mut ring = corner_shape(rect, radii, 1.).into_bez_path();
            let inner = corner_shape(rect.inset(-width), radii.inset(width as f32), 1.);
            ring.extend(inner.into_bez_path().elements().iter().copied());
            let (matrix, shape) = scene
                .commands
                .iter_mut()
                .find_map(|command| match command {
                    PaintCommand::Fill {
                        transform,
                        shape,
                        fill: Fill::EvenOdd,
                        ..
                    } => Some((transform, shape)),
                    _ => None,
                })
                .expect("continuous border ring");
            *matrix = Affine::scale(scale);
            *shape = ring.into();
        },
    );
}

#[plico_test::gpu]
fn rounded_clip_never_becomes_a_rectangular_occluder(mut renderer: Renderer) {
    let mut scene = Scene::new();
    scene.fill_rgb([220, 30, 40], [0., 0., 96., 72.]);
    scene.push_clip(&RoundedRect::from_rect(Rect::new(8., 8., 88., 64.), 24.));
    scene.fill_rgb([20, 80, 230], [0., 0., 96., 72.]);
    scene.pop_layer();

    let pixels = renderer.render_full(&scene, [96, 72]);
    assert_eq!(&pixels[..4], &[220, 30, 40, 255]);
    assert_eq!(renderer.batch_stats().occlusion_culled_draws, 0);
    assert_eq!(renderer.batch_stats().analytic_clip_draws, 1);
}

#[plico_test::gpu]
fn incremental_repaint_preserves_a_fractionally_cropped_continuous_clip() {
    let size = [280, 180];
    let background = [0.1, 0.2, 0.3, 1.];
    let (mut incremental, mut full) = renderer_pair();
    let mut partial_frames = 0;
    for x in [12., 27.5, 45.25, 27.5, 12.] {
        let mut scene = Scene::new();
        scene.push_box_clip(
            Affine::IDENTITY,
            BoxContour::new(Rect::new(12., 12., 170., 148.), 18.),
        );
        scene.clip_rect([19.25, 0., 200., 180.]);
        scene.fill_rgba([230, 130, 15, 195], [x, 8., x + 34., 39.]);
        scene.pop_layer();
        scene.pop_layer();

        let actual = incremental.read_scene(&scene, size, background, true);
        let expected = full.render_against(&scene, size, background);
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

#[plico_test::gpu]
fn interior_contour_bypasses_and_then_restores_a_rasterized_ancestor(mut renderer: Renderer) {
    let size = [480, 320];
    let outer = |scene: &mut Scene| {
        scene.push_box_clip(
            Affine::IDENTITY,
            BoxContour::new(Rect::new(8., 8., 472., 312.), 24.),
        );
        // This sibling overlaps the outer corner, forcing a raster mask.
        scene.push_clip(&kurbo::Circle::new((24., 24.), 20.));
        scene.fill_rect(Color::WHITE, [0., 0., 60., 60.]);
        scene.pop_layer();
    };
    let inner = |scene: &mut Scene, x: f64, y: f64| {
        scene.clip_rect([4., 4., 475., 315.]);
        scene.push_box_clip(
            Affine::IDENTITY,
            BoxContour::new(Rect::new(x, y, x + 240., y + 192.), 16.),
        );
        scene.fill_rect(Color::WHITE, [0., 0., 480., 320.]);
        scene.pop_layer();
        scene.pop_layer();
    };
    // The last child overlaps the outer corner's bounding box but its
    // curved edge remains inside the opaque region.
    for (x, y) in [(64., 64.), (97.25, 64.), (132.5, 64.), (20., 20.)] {
        let mut nested = Scene::new();
        outer(&mut nested);
        inner(&mut nested, x, y);
        nested.fill_rect(Color::WHITE, [400., 260., 480., 320.]);
        nested.pop_layer();
        let actual = renderer.render_full(&nested, size);
        assert_eq!(renderer.batch_stats().analytic_clip_draws, 1);
        let mut reference = Scene::new();
        outer(&mut reference);
        reference.fill_rect(Color::WHITE, [400., 260., 480., 320.]);
        reference.pop_layer();
        inner(&mut reference, x, y);
        let expected = renderer.render_full(&reference, size);
        assert_eq!(actual.iter().zip(expected).position(|(a, b)| *a != b), None);
    }
}

#[plico_test::gpu]
fn inset_contours_skip_only_fully_covered_ancestors(mut renderer: Renderer) {
    let size = [320, 240];
    let outer = Rect::new(5.25, 7.5, 310.25, 230.5);
    for (radius, inset) in [(28., 1.75), (14., 12.)] {
        let draw = |scene: &mut Scene| {
            scene.push_box_clip(
                Affine::IDENTITY,
                BoxContour::new(outer.inflate(-inset, -inset), radius),
            );
            scene.fill_rect(Color::WHITE, [0., 0., 320., 240.]);
            scene.pop_layer();
        };
        let mut scene = Scene::new();
        scene.push_box_clip(Affine::IDENTITY, BoxContour::new(outer, 28.));
        draw(&mut scene);
        scene.pop_layer();
        let actual = renderer.render_full(&scene, size);
        assert_eq!(renderer.raster_cache_stats()[0].0, 0);
        assert!(renderer.batch_stats().analytic_clip_draws > 0);
        let mut reference = Scene::new();
        draw(&mut reference);
        let expected = renderer.render_full(&reference, size);
        assert_eq!(actual.iter().zip(expected).position(|(a, b)| *a != b), None);
    }

    // A small-radius child can protrude through the parent's curved corners.
    let mut scene = Scene::new();
    scene.push_box_clip(Affine::IDENTITY, BoxContour::new(outer, 48.));
    scene.push_box_clip(
        Affine::IDENTITY,
        BoxContour::new(outer.inflate(-2., -2.), 4.),
    );
    scene.fill_rect(Color::WHITE, [0., 0., 320., 240.]);
    scene.pop_layer();
    scene.pop_layer();
    let pixels = renderer.render_full(&scene, size);
    assert_eq!(pixels[(11 * 320 + 10) * 4 + 3], 0);
    assert!(renderer.raster_cache_stats()[0].0 > 0);
}

#[plico_test::gpu]
fn changing_panel_sizes_keep_inset_shadows_off_the_raster_cache(mut renderer: Renderer) {
    use plico_renderer::TextContext;
    use plico_tree::{prelude::*, widgets::inset_shadow};

    #[rustfmt::skip]
    fn inset_panel(ui: &mut Ui<'_>) {
        column().size_full().radius(8.).border(1., Color::Border).clip(true).child(
            inset_shadow(plico::BoxShadow::new([0., 3.], 4., 0.8).color(Color::Foreground)).absolute_fill()
                .radius(8.),
        ).show(ui);
    }

    let mut source = TreeSource::new(plico_tree::testing::TestView(inset_panel));
    let mut text = TextContext::new();
    for width in [256, 288, 320] {
        let mut scene = Scene::new();
        draw_frame(&mut source, &mut scene, &mut text, (width, 160), 1.75);
        let pixels = renderer.render_full(&scene, [width * 7 / 4, 280]);
        assert!(pixels[(4 * width as usize * 7 / 4 + 60) * 4 + 3] > 0);
        assert_eq!(renderer.raster_cache_stats()[0].0, 0);
    }
}
