//! Common resources for full and nested fragment invalidation tests.
use super::{Affine, Scene};
use kurbo::Rect;
use peniko::{Blob, Color, ImageAlphaType, ImageData, ImageFormat};
use plico_renderer::paragraph::ParagraphRequest;
use std::sync::Arc;

pub(super) fn label(value: &str) -> Scene {
    let mut scene = Scene::new();
    scene.draw_paragraph(
        Arc::new(ParagraphRequest::new(value, 14.)),
        Affine::translate((8., 10.)),
    );
    scene
}

pub(super) fn image(color: [u8; 4]) -> Scene {
    let mut scene = Scene::new();
    let image = ImageData {
        data: Blob::new(Arc::new(color.to_vec())),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::AlphaPremultiplied,
        width: 1,
        height: 1,
    };
    scene.draw_image(
        (&image).into(),
        Affine::translate((16., 12.)) * Affine::scale(36.),
    );
    scene
}

pub(super) fn layer(alpha: f32) -> Scene {
    let mut scene = Scene::new();
    scene.push_clipped_layer(alpha, &Rect::new(0., 0., 300., 120.));
    for i in 0..512 {
        let x = (i % 32) as f64 * 9.;
        let y = (i / 32) as f64 * 7.;
        scene.fill_shape(Color::WHITE, &Rect::new(x, y, x + 10., y + 5.));
    }
    scene.pop_layer();
    scene
}
