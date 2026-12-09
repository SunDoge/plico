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
