//! Compare retained bitmap lists with identical input on two renderer revisions.
use super::scroll_visibility::profile_scenes;
use kurbo::{Affine, Rect};
use peniko::{Blob, Color, Fill, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use plico_renderer::{Scene, svg::SvgImage};
use std::sync::Arc;

fn tile_board() -> Scene {
    let images: Vec<_> = (0..16)
        .map(|i| {
            let pixels: Vec<_> = (0..24 * 24)
                .flat_map(|pixel| [35 + i * 10, (pixel / 3) as u8, 140, 255])
                .collect();
            ImageBrush::new(ImageData {
                data: Blob::new(Arc::new(pixels)),
                width: 24,
                height: 24,
                format: ImageFormat::Rgba8,
                alpha_type: ImageAlphaType::AlphaPremultiplied,
            })
        })
        .collect();
    let badge = SvgImage::parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8">
            <path d="M4 0L8 4 4 8 0 4Z" fill="#dbbc78"/>
        </svg>"##,
    )
    .unwrap();
    let mut board = Scene::new();
    for row in 0..24 {
        for column in 0..36 {
            let x = 24. + column as f64 * 34.;
            let y = 30. + row as f64 * 31.;
            board.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgb8(40, 46, 62),
                None,
                &Rect::new(x, y, x + 31., y + 28.).to_rounded_rect(4.),
            );
            let image = &images[(column + row * 5) % images.len()];
            board.draw_image(image.into(), Affine::translate((x + 3., y + 2.)));
            if (column + row) % 5 == 0 {
                board.draw_svg(
                    badge.document().clone(),
                    Affine::translate((x + 21., y + 17.)),
                );
            }
        }
    }
    board
}

#[test]
#[ignore = "manual end-to-end retained board benchmark; not a CI speed threshold"]
fn profile_bitmap_board_cursor() {
    let mut board = Scene::new();
    board.push_clip_layer(Affine::IDENTITY, &Rect::new(24., 30., 1248., 774.));
    board.append_scene(tile_board(), Affine::IDENTITY);
    board.pop_layer();
    let frames: Vec<_> = (0..48)
        .map(|frame| {
            let x = f64::from(24 + frame % 30 * 34);
            let y = f64::from(30 + frame % 19 * 31);
            let mut scene = Scene::new();
            scene.append_cached_scene(board.clone(), Affine::IDENTITY);
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                Color::from_rgba8(150, 176, 235, 100),
                None,
                &Rect::new(x, y, x + 31., y + 28.).to_rounded_rect(4.),
            );
            scene
        })
        .collect();
    profile_scenes(&frames, false);
}

#[test]
#[ignore = "manual end-to-end board clip benchmark; not a CI speed threshold"]
fn profile_bitmap_board_clip() {
    let board = tile_board();
    let frames: Vec<_> = (0_u32..48)
        .map(|frame| {
            let reach = f64::from(24 - frame.abs_diff(24));
            let mut scene = Scene::new();
            scene.push_clip_layer(
                Affine::IDENTITY,
                &Rect::new(24., 30., 1248., 670.25 + reach * 4.),
            );
            scene.append_cached_scene(board.clone(), Affine::IDENTITY);
            scene.pop_layer();
            scene
        })
        .collect();
    profile_scenes(&frames, false);
}
