use std::sync::Arc;

use peniko::{Blob, ImageAlphaType, ImageData, ImageFormat};

pub fn rgba8_image(
    [width, height]: [u32; 2],
    alpha_type: ImageAlphaType,
    pixels: Vec<u8>,
) -> ImageData {
    ImageData {
        data: Blob::new(Arc::new(pixels)),
        format: ImageFormat::Rgba8,
        alpha_type,
        width,
        height,
    }
}

pub fn sample_image() -> (ImageData, Vec<u8>) {
    let pixels: Vec<u8> = (0..12)
        .flat_map(|i| {
            [
                ((i * 73) % 256) as u8,
                ((i * 117 + 31) % 256) as u8,
                ((i * 43 + 19) % 256) as u8,
                255,
            ]
        })
        .collect();
    (
        rgba8_image([4, 3], ImageAlphaType::AlphaPremultiplied, pixels.clone()),
        pixels,
    )
}

pub fn solid_pixel(rgba: [u8; 4]) -> ImageData {
    rgba8_image([1, 1], ImageAlphaType::AlphaPremultiplied, rgba.to_vec())
}

/// Odd dimensions exercise both partial mip edges during minification.
pub fn odd_checkerboard(alpha: ImageAlphaType, even: [u8; 4], odd: [u8; 4]) -> ImageData {
    let [width, height] = [257, 193];
    let pixels = (0..height)
        .flat_map(|y| (0..width).flat_map(move |x| if (x + y) % 2 == 0 { even } else { odd }))
        .collect();
    rgba8_image([width, height], alpha, pixels)
}

pub fn pixel_at(frame: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    assert!(x < width, "pixel column {x} outside width {width}");
    let start = (y as usize * width as usize + x as usize) * 4;
    frame[start..start + 4].try_into().unwrap()
}
