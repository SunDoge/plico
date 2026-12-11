use crate::render_fixture::{render_full, render_incremental};
use std::sync::Arc;

use kurbo::{Affine, Rect};
use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use plico_renderer::Scene;
use plico_wgpu::{Draw, Renderer};

fn image(pixels: Vec<u8>) -> ImageBrush {
    ImageBrush::new(ImageData {
        data: Blob::new(Arc::new(pixels)),
        width: 16,
        height: 16,
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
    })
}

fn bitmap_list(image: &ImageBrush, count: u32, clip: Rect) -> Scene {
    let mut scene = Scene::new();
    scene.push_clip_layer(Affine::IDENTITY, &clip);
    for row in 0..count {
        let y = f64::from(row) * 40.;
        scene.draw_image(image.into(), Affine::translate((2., y + 4.)));
        scene.draw_image(
            image.into(),
            Affine::translate((43., y + 4.)) * Affine::rotate(0.12),
        );
    }
    scene.pop_layer();
    scene
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn hidden_bitmaps_skip_preparation_and_reappear_with_their_original_pixels() {
    let mut partial = pollster::block_on(Renderer::new()).unwrap();
    let mut full = pollster::block_on(Renderer::new()).unwrap();
    let size = [64, 320];
    let source = image([199, 65, 37, 255].repeat(256));
    let tall = bitmap_list(&source, 8, Rect::new(0., 0., 64., 320.));
    let reference = render_full(&mut full, &tall, size);

    for (frame, y) in [0_u32, 120, 200, 0].into_iter().enumerate() {
        let scene = bitmap_list(
            &source,
            8,
            Rect::new(0., f64::from(y), 64., f64::from(y + 69)),
        );
        let prepared = partial.prepare_scene(&scene, size).unwrap();
        assert_eq!(
            prepared
                .draws()
                .into_iter()
                .filter(|draw| matches!(draw, Draw::Image(_)))
                .count(),
            4
        );
        if frame == 0 {
            assert_eq!(partial.raster_cache_stats()[0].0, 1);
        }
        let actual = render_incremental(&mut partial, &scene, size);
        for (row, pixels) in actual.as_chunks::<{ 64 * 4 }>().0.iter().enumerate() {
            let row_start = row * 64 * 4;
            if (y as usize..y as usize + 69).contains(&row) {
                assert_eq!(pixels, &reference[row_start..row_start + 64 * 4]);
            } else {
                assert!(pixels.iter().all(|&byte| byte == 0));
            }
        }
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn hidden_bitmap_sources_are_still_validated() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let image = image(vec![255; 4]);
    for angle in [0., 0.3] {
        let mut scene = Scene::new();
        scene.draw_image(
            (&image).into(),
            Affine::translate((5., 200.)) * Affine::rotate(angle),
        );
        assert!(
            renderer
                .render_scene(&scene, [64, 64], [0.; 4], true)
                .unwrap_err()
                .to_string()
                .contains("truncated pixels")
        );
    }
}
