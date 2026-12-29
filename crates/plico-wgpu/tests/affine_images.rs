use crate::image_fixture::{odd_checkerboard, sample_image};
use crate::prelude::*;

use kurbo::{Circle, Shape};
use peniko::{Extend, Fill, ImageAlphaType, ImageBrush, ImageQuality};
#[plico_test::gpu]
fn rotated_sheared_and_reflected_images_sample_the_original_source(mut renderer: Renderer) {
    let (image, pixels) = sample_image();
    let mut brush = ImageBrush::new(image);
    brush.sampler.quality = ImageQuality::Low;
    for transform in [
        Affine::translate((40., 10.)) * Affine::rotate(0.35) * Affine::scale_non_uniform(8., 6.),
        Affine::translate((15., 20.)) * Affine::skew(0.3, -0.15) * Affine::scale(6.),
        Affine::translate((75., 15.)) * Affine::scale_non_uniform(-8., 7.),
    ] {
        let mut scene = Scene::new();
        scene.draw_image((&brush).into(), transform);
        let actual = renderer.render_full(&scene, [96, 64]);
        let inverse = transform.inverse();
        let mut checked = 0;
        for y in 0..64 {
            for x in 0..96 {
                let p = inverse * kurbo::Point::new(x as f64 + 0.5, y as f64 + 0.5);
                let actual = &actual[(y * 96 + x) * 4..(y * 96 + x) * 4 + 4];
                if p.x > 0.3 && p.x < 3.7 && p.y > 0.3 && p.y < 2.7 {
                    let i = (p.y.floor() as usize * 4 + p.x.floor() as usize) * 4;
                    assert_eq!(actual, &pixels[i..i + 4], "at {x},{y} with {transform:?}");
                    checked += 1;
                } else if p.x < -0.3 || p.x > 4.3 || p.y < -0.3 || p.y > 3.3 {
                    assert_eq!(actual, [0; 4]);
                }
            }
        }
        assert!(checked > 100);
    }
}

// A 4×3 reference texture repeats on x and reflects on y. Only compare
// samples clearly inside or outside each shape, away from the AA band.
fn assert_tiled_circle(
    image: &[u8],
    [width, height]: [u32; 2],
    texture: &[u8],
    transform: Affine,
    brush_transform: Affine,
    distance: impl Fn(f64) -> f64,
    [inside, outside]: [f64; 2],
) {
    let local = transform.inverse();
    let sample = (transform * brush_transform).inverse();
    let mut checked = 0;
    for y in 0..height {
        for x in 0..width {
            let p = kurbo::Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let d = distance((local * p).distance((2., 1.5).into()));
            let actual = pixel_at(image, width, x, y);
            if d < inside {
                let uv = sample * p;
                let sx = (uv.x.floor() as i32).rem_euclid(4) as u32;
                let sy = (uv.y.floor() as i32).rem_euclid(6) as u32;
                let expected = pixel_at(texture, 4, sx, sy.min(5 - sy));
                assert_eq!(actual, expected, "brush sample {x},{y}");
                checked += 1;
            } else if d > outside {
                assert_eq!(actual, [0; 4], "unexpected coverage at {x},{y}");
            }
        }
    }
    assert!(checked > 100);
}

#[plico_test::gpu]
fn arbitrary_image_fill_preserves_shape_and_affine_brush_coordinates(mut renderer: Renderer) {
    let (image, pixels) = sample_image();
    let mut brush = ImageBrush::new(image);
    brush.sampler.quality = ImageQuality::Low;
    brush.sampler.x_extend = Extend::Repeat;
    brush.sampler.y_extend = Extend::Reflect;
    let shape = Circle::new((2., 1.5), 1.2).to_path(0.001);
    let transform = Affine::translate((25., 12.)) * Affine::rotate(-0.25) * Affine::scale(10.);
    let brush_transform =
        Affine::translate((0.2, -0.3)) * Affine::skew(0.25, 0.1) * Affine::scale(0.7);
    let mut scene = Scene::new();
    scene.fill(
        Fill::NonZero,
        transform,
        &brush,
        Some(brush_transform),
        &shape,
    );
    let actual = renderer.render_full(&scene, [80, 64]);
    assert_tiled_circle(
        &actual,
        [80, 64],
        &pixels,
        transform,
        brush_transform,
        |d| d,
        [0.9, 1.5],
    );
}
#[plico_test::gpu]
fn affine_image_motion_clips_and_mask_restoration_match_full_redraw() {
    let (image, _) = sample_image();
    let mut brush = ImageBrush::new(image.clone());
    brush.sampler.quality = ImageQuality::High;
    let (mut partial, mut full) = renderer_pair();
    for frame in 0..7 {
        let mut scene = Scene::new();
        scene.push_clipped_layer(0.75, &Circle::new((40., 32.), 25.));
        if frame < 6 {
            scene.draw_image(
                (&brush).into(),
                Affine::translate((25. + frame as f64 * 0.25, 15.))
                    * Affine::rotate(0.15 + frame as f64 * 0.04)
                    * Affine::scale(8.),
            );
        }
        scene.fill_rgb([0, 255, 0], [50., 22., 60., 32.]);
        scene.pop_layer();
        let actual = partial.render_incremental(&scene, [80, 64]);
        assert_eq!(actual, full.render_full(&scene, [80, 64]));
        assert_eq!(
            pixel_at(&actual, 80, 55, 27),
            [0, 191, 0, 191],
            "image coverage mask leaked into following draw"
        );
    }
    let uploads = partial.image_uploads();
    let quad = plico_wgpu::image::ImageQuad {
        quality: ImageQuality::High,
        ..plico_wgpu::image::ImageQuad::new(Quad::new([0., 0., 8., 8.], [1.; 4]), image)
    };
    partial.render_draws(&[Draw::Image(&quad)], [80, 64], [0.; 4]);
    assert_eq!(
        uploads,
        partial.image_uploads(),
        "a live source returning after one frame should reuse its upload"
    );
}

#[plico_test::gpu]
fn image_path_fill_preserves_even_odd_holes(mut renderer: Renderer) {
    let (image, _) = sample_image();
    let mut brush = ImageBrush::new(image);
    brush.sampler.quality = ImageQuality::Low;
    let mut path = Rect::new(0., 0., 4., 3.).to_path(0.1);
    path.extend(Rect::new(1., 1., 3., 2.).to_path(0.1));
    let transform = Affine::translate((12., 5.)) * Affine::rotate(0.2) * Affine::scale(10.);
    let mut scene = Scene::new();
    scene.fill(Fill::EvenOdd, transform, &brush, None, &path);
    let pixels = renderer.render_full(&scene, [80, 64]);
    let mut hole = 0;
    let mut filled = 0;
    for y in 0..64 {
        for x in 0..80 {
            let p = transform.inverse() * kurbo::Point::new(x as f64 + 0.5, y as f64 + 0.5);
            let alpha = pixels[(y * 80 + x) * 4 + 3];
            if p.x > 1.25 && p.x < 2.75 && p.y > 1.25 && p.y < 1.75 {
                assert_eq!(alpha, 0);
                hole += 1;
            }
            if p.x > 0.25 && p.x < 3.75 && p.y > 0.25 && p.y < 0.75 {
                assert_eq!(alpha, 255);
                filled += 1;
            }
        }
    }
    assert!(hole > 4 && filled > 4);
}

#[plico_test::gpu]
fn image_stroke_keeps_ring_coverage_and_independent_brush_coordinates(mut renderer: Renderer) {
    let (image, pixels) = sample_image();
    let mut brush = ImageBrush::new(image);
    brush.sampler.quality = ImageQuality::Low;
    brush.sampler.x_extend = Extend::Repeat;
    brush.sampler.y_extend = Extend::Reflect;
    let transform = Affine::translate((30., 16.)) * Affine::rotate(0.3) * Affine::scale(12.);
    let brush_transform =
        Affine::translate((0.3, -0.2)) * Affine::skew(0.2, 0.1) * Affine::scale(0.6);
    let circle = Circle::new((2., 1.5), 1.2);
    let mut scene = Scene::new();
    scene.stroke(
        &kurbo::Stroke::new(0.5),
        transform,
        &brush,
        Some(brush_transform),
        &circle,
    );
    let actual = renderer.render_full(&scene, [96, 80]);
    assert_tiled_circle(
        &actual,
        [96, 80],
        &pixels,
        transform,
        brush_transform,
        |d| (d - 1.2).abs(),
        [0.12, 0.4],
    );
    let uploads = renderer.image_uploads();
    assert_eq!(renderer.render_full(&scene, [96, 80]), actual);
    assert_eq!(
        renderer.image_uploads(),
        uploads,
        "unchanged stroke reuploaded resources"
    );
}

#[plico_test::gpu]
fn moving_dashed_image_strokes_restore_parent_masks_and_match_full_redraw() {
    let (image, _) = sample_image();
    let mut brush = ImageBrush::new(image);
    brush.sampler.quality = ImageQuality::High;
    brush.sampler.x_extend = Extend::Repeat;
    brush.sampler.y_extend = Extend::Reflect;
    brush.sampler.alpha = 0.8;
    let (mut partial, mut full) = renderer_pair();
    for frame in 0..8 {
        let mut scene = Scene::new();
        scene.push_clipped_layer(0.75, &Circle::new((40., 32.), 27.));
        if frame < 7 {
            let style = kurbo::Stroke::new(4.)
                .with_caps(kurbo::Cap::Round)
                .with_dashes(frame as f64 * 0.3, [5., 3.]);
            scene.stroke(
                &style,
                Affine::translate((frame as f64 * 0.25, 0.)) * Affine::skew(0.15, 0.),
                &brush,
                Some(Affine::scale(7.)),
                &Circle::new((32., 28.), 19.),
            );
        }
        scene.fill_rgb([255, 0, 255], [35., 25., 45., 35.]);
        scene.pop_layer();
        let actual = partial.assert_replay(&mut full, &scene, [80, 64], [0.; 4], frame);
        assert_eq!(
            pixel_at(&actual, 80, 40, 30),
            [191, 0, 191, 191],
            "stroke mask leaked to next draw"
        );
    }
}

#[plico_test::gpu]
fn mipmapped_affine_brushes_cross_extension_seams_and_match_partial_redraw() {
    let image = odd_checkerboard(ImageAlphaType::AlphaPremultiplied, [0, 0, 0, 255], [255; 4]);
    let (mut partial, mut full) = renderer_pair();
    let mut partial_frames = 0;
    for quality in [ImageQuality::Medium, ImageQuality::High] {
        for (frame, extend) in [Extend::Repeat, Extend::Reflect, Extend::Pad, Extend::Repeat]
            .into_iter()
            .enumerate()
        {
            let mut brush = ImageBrush::new(image.clone());
            brush.sampler.quality = quality;
            brush.sampler.x_extend = extend;
            brush.sampler.y_extend = Extend::Reflect;
            let mut scene = Scene::new();
            scene.push_clip(&Circle::new((64., 48.), 40.));
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                &brush,
                Some(
                    Affine::translate((-9. + frame as f64 * 0.37, -11.))
                        * Affine::rotate(0.15 + frame as f64 * 0.13)
                        * Affine::scale(1. / (12. + frame as f64)),
                ),
                &Rect::new(0., 0., 128., 96.),
            );
            scene.pop_layer();
            let actual = partial.render_incremental(&scene, [128, 96]);
            if partial.scene_damage_coverage([128, 96]) < 1. {
                partial_frames += 1;
            }
            let expected = full.render_full(&scene, [128, 96]);
            assert_pixels!(
                actual,
                expected,
                0,
                "damage: {quality:?} {extend:?} {frame}"
            );
            for y in 0..96 {
                for x in 0..128 {
                    if (x as f64 + 0.5 - 64.).hypot(y as f64 + 0.5 - 48.) < 36. {
                        let pixel = &actual[(y * 128 + x) * 4..(y * 128 + x) * 4 + 4];
                        for &channel in &pixel[..3] {
                            assert!(
                                channel.abs_diff(128) <= 1,
                                "mip/seam artifact at {x},{y}: {pixel:?}, {quality:?} {extend:?}"
                            );
                        }
                        assert_eq!(pixel[3], 255);
                    }
                }
            }
        }
    }
    assert!(partial_frames > 0, "fixture only exercised full redraw");
}
