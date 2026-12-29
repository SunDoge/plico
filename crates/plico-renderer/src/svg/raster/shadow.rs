//! Match resvg's feDropShadow flood and 8-bit color conversions. Blurring
//! the input RGB is redundant because the flood replaces every channel.
use std::sync::LazyLock;

use resvg::tiny_skia::{BlendMode, Color, Pixmap, PixmapPaint, Transform};

static TO_LINEAR: LazyLock<[u8; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let c = i as f64 / 255.;
        let v = if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        };
        (v * 255.).round() as u8
    })
});

static TO_SRGB: LazyLock<[u8; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let c = i as f64 / 255.;
        let v = if c <= 0.0031308 {
            c * 12.92
        } else {
            1.055 * c.powf(1. / 2.4) - 0.055
        };
        (v * 255.).round() as u8
    })
});

fn convert(pixels: &mut Pixmap, table: &[u8; 256]) {
    for pixel in pixels.data_mut().as_chunks_mut::<4>().0 {
        if pixel[3] == 0 {
            continue;
        }
        let alpha = f32::from(pixel[3]) / 255.;
        for c in &mut pixel[..3] {
            let input = (f32::from(*c) / alpha + 0.5) as u8;
            *c = (f32::from(table[usize::from(input)]) * alpha + 0.5) as u8;
        }
    }
}

pub(super) fn apply(
    layer: &mut Pixmap,
    alpha: &[u8],
    [r, g, b, a]: [u8; 4],
    linear: bool,
    dx: i32,
    dy: i32,
) -> Option<()> {
    let mut shadow = Pixmap::new(layer.width(), layer.height())?;
    let color = Color::from_rgba8(r, g, b, a);
    for (dst, &coverage) in shadow.pixels_mut().iter_mut().zip(alpha) {
        let mut color = color;
        color.apply_opacity(f32::from(coverage) / 255.);
        *dst = color.premultiply().to_color_u8();
    }
    if linear {
        convert(layer, &TO_LINEAR);
        convert(&mut shadow, &TO_LINEAR);
    } else {
        convert(&mut shadow, &TO_SRGB);
    }
    let paint = PixmapPaint {
        blend_mode: BlendMode::DestinationOver,
        ..Default::default()
    };
    layer.draw_pixmap(dx, dy, shadow.as_ref(), &paint, Transform::identity(), None);
    if linear {
        convert(layer, &TO_SRGB);
    }
    Some(())
}
