#![cfg(all(feature = "system-text", target_os = "linux"))]

use kurbo::{Affine, Point, Rect, Shape};
use plico_renderer::{Scene, TextContext, text::layout_text_styled};
use plico_wgpu::Renderer;
use std::sync::Arc;

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn positioned_glyphs_batch_with_the_same_pixels_as_separate_rasters() {
    let mut text = TextContext::new();
    let glyphs = [
        ("A", [245, 75, 12, 180]),
        ("e\u{301}", [20, 220, 135, 210]),
        ("g", [50, 90, 240, 255]),
        ("🙂", [240, 210, 32, 255]),
        ("Ж", [245, 75, 12, 180]),
    ]
    .map(|(value, color)| {
        let layout = layout_text_styled(
            &mut text,
            Arc::from(value),
            18.,
            400.,
            false,
            None,
            Default::default(),
            color,
            Arc::from([]),
            None,
            None,
        );
        text.glyph_scene_scaled(&layout, 1.5)
    });
    let size = [250, 92];
    let clip = Rect::new(4.25, 3.5, 229.75, 80.5);
    let background = [0.; 4];
    let mut batched = pollster::block_on(Renderer::new()).unwrap();
    let mut general = pollster::block_on(Renderer::new()).unwrap();
    general.force_general_pipelines(true);
    let mut reference = pollster::block_on(Renderer::new()).unwrap();
    let mut initial_textures = 0;
    let mut previous_uploads = 0;
    let mut previous_bytes = 0;
    for (frame, (y, rounded)) in [
        (0.375, false),
        (9.375, false),
        (0.375, false),
        (0.375, false),
        (0.375, true),
    ]
    .into_iter()
    .enumerate()
    {
        let push_clip = |scene: &mut Scene| {
            if rounded {
                scene.push_clip_layer(Affine::IDENTITY, &clip.to_rounded_rect(14.));
            } else {
                scene.push_clip_layer(Affine::IDENTITY, &clip);
            }
        };
        let mut scene = Scene::new();
        push_clip(&mut scene);
        let mut individual = Vec::new();
        for row in 0..2 {
            for column in 0..12 {
                let glyph = if frame == 2 && column == 4 && row == 0 {
                    4
                } else {
                    (column + row) % 4
                };
                let cell = &glyphs[glyph];
                let place = Affine::translate((column as f64 * 19. + 0.75, row as f64 * 39. + y));
                scene.append_scene(cell.as_ref().clone(), place);
                let mut one = Scene::new();
                push_clip(&mut one);
                one.append_scene(cell.as_ref().clone(), place);
                one.pop_layer();
                individual.push(reference.prepare_scene(&one, size).unwrap());
            }
        }
        scene.pop_layer();
        let draws: Vec<_> = individual
            .iter()
            .flat_map(|cell| cell.draw_iter())
            .collect();
        let expected = reference
            .render_items(&draws, size, background, 0.)
            .unwrap();
        let sources: std::collections::HashSet<_> = draws
            .iter()
            .filter_map(|draw| match draw {
                plico_wgpu::Draw::Image(image) => Some(image.image.data.id()),
                _ => None,
            })
            .collect();
        assert!(sources.len() > 1, "frame {frame}");
        let mut actual = batched
            .render_scene(&scene, size, background, true)
            .unwrap();
        if frame == 0 {
            for _ in 0..2_000 {
                if batched.batch_stats().color_glyph_draw_calls == 1 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
                actual = batched
                    .render_scene(&scene, size, background, false)
                    .unwrap();
            }
        }
        let joined = general
            .render_scene(&scene, size, background, false)
            .unwrap();
        assert!(joined == actual, "general pipeline, frame {frame}");
        assert_eq!(actual.len(), expected.len());
        let stats = batched.batch_stats();
        for (channel, (&a, &b)) in actual.iter().zip(&expected).enumerate() {
            if a == b {
                continue;
            }
            let pixel = channel / 4;
            let x = (pixel % size[0] as usize) as f64;
            let y = (pixel / size[0] as usize) as f64;
            let inside = |point| {
                if rounded {
                    clip.to_rounded_rect(14.).contains(point)
                } else {
                    clip.contains(point)
                }
            };
            let covered_corners = [
                Point::new(x, y),
                Point::new(x + 1., y),
                Point::new(x, y + 1.),
                Point::new(x + 1., y + 1.),
            ]
            .into_iter()
            .filter(|&corner| inside(corner))
            .count();
            // Different shader interpolation paths can round partial clip
            // coverage to adjacent RGBA8 values at the same pixel.
            assert!(
                (1..4).contains(&covered_corners) && a.abs_diff(b) == 1,
                "frame {frame}, channel {channel}: {a} != {b}"
            );
        }
        assert_eq!(stats.draw_calls, 1, "frame {frame}");
        assert_eq!(stats.color_glyph_draw_calls, 1, "frame {frame}");
        if rounded {
            // Scene preparation can strip the contour from fully covered
            // glyphs before the batch encoder gets a chance to skip it.
            let remaining = stats.analytic_clip_draws - stats.clip_coverage_skips;
            assert!((1..stats.instances).contains(&remaining), "{stats:?}");
        }
        let (textures, _, uploads, hits) = batched.image_cache_stats();
        let uploaded_bytes = batched.image_upload_bytes();
        if frame == 0 {
            initial_textures = textures;
            assert_eq!(hits, 0);
            assert!(uploads > 0);
        } else {
            assert_eq!(textures, initial_textures, "frame {frame}");
            assert_eq!(
                uploads - previous_uploads,
                u64::from(frame == 2),
                "frame {frame}"
            );
            let bytes = uploaded_bytes - previous_bytes;
            if frame == 2 {
                assert!((1..8192).contains(&bytes));
            } else {
                assert_eq!(bytes, 0);
            }
        }
        previous_uploads = uploads;
        previous_bytes = uploaded_bytes;
    }
}

#[test]
#[ignore = "requires a working wgpu adapter and system fonts"]
fn native_bitmaps_survive_the_gpu_image_path_without_dark_alpha_fringes() {
    use peniko::{Color, ImageQuality};
    use plico_native::text::{SystemText, TextRequest};
    use plico_renderer::image::RasterImage;

    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let mut system = SystemText::new(1024 * 1024).unwrap();
    for scale in [1., 1.5, 2.] {
        let mut request = TextRequest::new("SsS fi 中文");
        request.scale = scale;
        request.color = [255, 0, 0, 180];
        let bitmap = system.rasterize(&request).unwrap();
        let raster = RasterImage::from_rgba(
            image::RgbaImage::from_raw(bitmap.pixels[0], bitmap.pixels[1], bitmap.rgba.clone())
                .unwrap(),
        )
        .with_quality(ImageQuality::Low);
        let mut scene = Scene::new();
        scene.draw_image(raster.brush().into(), Affine::translate((3., 5.)));
        // The opaque clear means premultiplied and straight-alpha output are identical.
        let size = [bitmap.pixels[0] + 6, bitmap.pixels[1] + 10];
        let output = renderer
            .render_scene(&scene, size, Color::WHITE.components, false)
            .unwrap();
        for y in 0..bitmap.pixels[1] {
            for x in 0..bitmap.pixels[0] {
                let i = (y as usize * bitmap.pixels[0] as usize + x as usize) * 4;
                let src = &bitmap.rgba[i..i + 4];
                let index = ((y + 5) * size[0] + x + 3) as usize * 4;
                let actual = &output[index..index + 4];
                for channel in 0..3 {
                    let expected = ((u32::from(src[channel]) * u32::from(src[3])
                        + 255 * (255 - u32::from(src[3]))
                        + 127)
                        / 255) as u8;
                    assert!(
                        actual[channel].abs_diff(expected) <= 1,
                        "{scale}x pixel {x},{y}: {actual:?}, expected {expected}"
                    );
                }
                assert_eq!(actual[3], 255);
            }
        }
    }
}
