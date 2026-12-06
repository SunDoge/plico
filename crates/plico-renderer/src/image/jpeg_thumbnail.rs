//! Reduced-resolution IDCT for thumbnails of ordinary color JPEGs.

use super::{DecodeLimits, thumbnail_box, thumbnail_dimensions};
use image::{DynamicImage, RgbaImage, metadata::Orientation};
use libjpeg_turbo_rs::{Decoder, PixelFormat, ScalingFactor};

pub(super) fn decode(
    bytes: &[u8],
    limits: DecodeLimits,
    max_side: u32,
) -> image::ImageResult<Option<RgbaImage>> {
    let max_dimension = limits.max_dimension.min(u16::MAX as u32) as usize;
    let decoder_limits = libjpeg_turbo_rs::DecodeLimits {
        max_width: max_dimension,
        max_height: max_dimension,
        max_pixels: limits.max_rgba_bytes / 4,
        max_memory: Some(limits.max_rgba_bytes),
        ..Default::default()
    };
    let Ok(decoder) = Decoder::new_with_limits(bytes, decoder_limits) else {
        return Ok(None);
    };
    let header = decoder.header();
    let (width, height) = (u32::from(header.width), u32::from(header.height));
    limits.check_dimensions(width, height)?;
    if header.precision != 8
        || header.is_progressive
        || header.is_lossless
        || header.components.len() != 3
    {
        return Ok(None);
    }
    let longest = width.max(height);
    // Keep the decoded image at least as large as the requested thumbnail.
    let Some(divisor) = [8, 4, 2]
        .into_iter()
        .find(|&divisor| longest.div_ceil(divisor) >= max_side)
    else {
        return Ok(None);
    };
    let orientation = decoder
        .exif_orientation()
        .and_then(Orientation::from_exif)
        .unwrap_or(Orientation::NoTransforms);
    let oriented = match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => [height, width],
        _ => [width, height],
    };
    let Some(target) = thumbnail_dimensions(oriented[0], oriented[1], max_side) else {
        return Ok(None);
    };
    let Ok(decoded) = decoder
        .with_output_format(PixelFormat::Rgba)
        .with_scale(ScalingFactor::new(1, divisor))
        .with_stop_on_warning(true)
        .decode_image()
    else {
        return Ok(None);
    };
    let decoded_size = [width.div_ceil(divisor), height.div_ceil(divisor)];
    if decoded.pixel_format != PixelFormat::Rgba
        || (decoded.width, decoded.height) != (decoded_size[0] as usize, decoded_size[1] as usize)
    {
        return Ok(None);
    }
    let Some(rgba) = RgbaImage::from_raw(decoded_size[0], decoded_size[1], decoded.data) else {
        return Ok(None);
    };
    let mut image = DynamicImage::ImageRgba8(rgba);
    image.apply_orientation(orientation);
    let rgba = image.into_rgba8();
    let size = [rgba.width(), rgba.height()];
    if size == target {
        Ok(Some(rgba))
    } else {
        Ok(thumbnail_box::resize::<4>(rgba.as_raw(), size, target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::RasterImage;

    fn portrait() -> Vec<u8> {
        let [width, height] = [257, 385];
        let rgb = image::RgbImage::from_fn(width, height, |_, y| {
            if y < height / 2 {
                image::Rgb([230, 10, 20])
            } else {
                image::Rgb([10, 20, 230])
            }
        });
        // Little-endian TIFF with one SHORT orientation value (90° CW).
        let exif = [
            b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
        ];
        libjpeg_turbo_rs::Encoder::new(
            rgb.as_raw(),
            width as usize,
            height as usize,
            PixelFormat::Rgb,
        )
        .exif_data(&exif)
        .encode()
        .unwrap()
    }

    #[test]
    fn reduced_decode_preserves_orientation_and_original_aspect_ratio() {
        let bytes = portrait();
        let limits = DecodeLimits::default();
        let thumbnail = decode(&bytes, limits, 128).unwrap().unwrap();
        assert_eq!(thumbnail.dimensions(), (128, 85));
        let [r, _, b, a] = thumbnail.get_pixel(12, 42).0;
        assert!(b > r && a == 255);
        let [r, _, b, a] = thumbnail.get_pixel(116, 42).0;
        assert!(r > b && a == 255);

        let full = RasterImage::decode_with_limits(&bytes, limits).unwrap();
        assert_eq!(full.size(), [385., 257.]);
        assert!(decode(&bytes, limits, 512).unwrap().is_none());
    }

    #[test]
    fn original_dimensions_and_pixel_budget_apply_to_reduced_decode() {
        let bytes = portrait();
        for limits in [
            DecodeLimits {
                max_dimension: 384,
                ..DecodeLimits::default()
            },
            DecodeLimits {
                max_rgba_bytes: 128 * 128 * 4,
                ..DecodeLimits::default()
            },
        ] {
            assert!(matches!(
                RasterImage::decode_scaled_with_limits(&bytes, limits, 128),
                Err(image::ImageError::Limits(_))
            ));
        }
    }
}
