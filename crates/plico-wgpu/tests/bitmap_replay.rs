use std::sync::Arc;

use kurbo::{Affine, Rect};
use peniko::{Blob, Brush, Color, Fill, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use plico_renderer::{PaintCommand, PictureSource, Scene};
use plico_wgpu::Renderer;

fn cover(red: u8) -> ImageBrush {
    let pixels: Vec<_> = (0..192)
        .flat_map(|index| [red, 85 + (index % 16) as u8 * 8, 109, 245])
        .collect();
    ImageBrush::new(ImageData {
        data: Blob::new(Arc::new(pixels)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: 12,
        height: 16,
    })
}

fn grid(columns: u32, rows: u32, clipped: bool) -> Scene {
    let mut grid = Scene::new();
    if clipped {
        grid.push_clip_layer(
            Affine::IDENTITY,
            &Rect::new(4.5, 5.5, f64::from(columns) * 20., f64::from(rows) * 22.)
                .to_rounded_rect(14.),
        );
    }
    let images: Vec<_> = (0..16).map(|i| cover(23 + i * 5)).collect();
    for row in 0..rows {
        for col in 0..columns {
            let image = &images[(col as usize + row as usize * 7) % images.len()];
            let transform = Affine::translate((f64::from(col) * 20. + 2.25, f64::from(row) * 22.))
                * Affine::scale(1.18);
            if clipped && (row + col) % 2 == 1 {
                grid.draw_filtered_picture(
                    PictureSource::Bitmap(image.clone()),
                    transform,
                    Some(Color::from_rgb8(248, 138, 87)),
                    true,
                );
            } else {
                grid.draw_image(image.into(), transform);
            }
        }
    }
    if clipped {
        grid.pop_layer();
    }
    grid
}

fn frame(grid: &Scene, x: f64) -> Scene {
    let mut scene = Scene::new();
    scene.append_cached_scene(grid.clone(), Affine::IDENTITY);
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::from_rgba8(240, 44, 97, 178),
        None,
        &Rect::new(x, 94.25, x + 9., 103.5),
    );
    scene
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn bitmap_replay_preserves_pixels_and_observes_replaced_cover() {
    for clipped in [false, true] {
        let original = grid(12, 12, clipped);
        let mut updated = original.clone();
        let PaintCommand::Fill { brush, .. } = &mut updated.commands[usize::from(clipped) + 50]
        else {
            panic!("expected an unfiltered cover");
        };
        *brush = Brush::Image(cover(230));
        let mut kept = pollster::block_on(Renderer::new()).unwrap();
        let mut full = pollster::block_on(Renderer::new()).unwrap();
        let mut pixels_before_replacement = Vec::new();
        for (index, (grid, x, size, prepares)) in [
            (&original, 13., [240, 264], 2),
            (&original, 23., [240, 264], 1),
            (&updated, 23., [240, 264], 2),
            (&updated, 37., [240, 264], 1),
            (&updated, 37., [220, 230], 2),
            (&updated, 53., [220, 230], 1),
        ]
        .into_iter()
        .enumerate()
        {
            let scene = frame(grid, x);
            let before = kept.scene_prepare_stats().0;
            let actual = kept.render_scene(&scene, size, [0.; 4], true).unwrap();
            let expected = full
                .render_scene(&scene.flattened(), size, [0.; 4], false)
                .unwrap();
            assert!(actual == expected, "clipped={clipped}, frame={index}");
            assert_eq!(kept.scene_prepare_stats().0 - before, prepares);
            if prepares == 1 {
                assert!(kept.scene_damage_coverage(size) < 0.02);
            }
            if index == 1 {
                pixels_before_replacement = actual;
            } else if index == 2 {
                assert_ne!(pixels_before_replacement, actual);
            }
        }
    }
}

#[path = "support/replay_profile.rs"]
mod replay_profile;

#[test]
#[ignore = "manual GPU bitmap snapshot submission benchmark; not a CI threshold"]
fn profile_retained_bitmap_submission() {
    let grid = grid(64, 36, false);
    let retained: Vec<_> = (0..48)
        .map(|index| frame(&grid, 10. + f64::from(index) * 25.))
        .collect();
    replay_profile::profile_submission(&retained, [1280, 800]);
}
