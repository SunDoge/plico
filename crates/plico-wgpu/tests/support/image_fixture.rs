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
