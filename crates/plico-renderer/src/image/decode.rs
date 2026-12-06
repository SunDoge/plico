use super::{DecodeLimits, jpeg_thumbnail, png_thumbnail, thumbnail_box, thumbnail_dimensions};

pub(super) fn pixels(
    bytes: &[u8],
    limits: DecodeLimits,
    max_side: u32,
) -> image::ImageResult<(image::RgbaImage, bool)> {
    limits.check_input(bytes)?;
    let format = image::guess_format(bytes)?;
    if format == image::ImageFormat::Png
        && max_side > 0
        && let Some((image, opaque)) = png_thumbnail::decode(bytes, limits, max_side)
    {
        return Ok((image, opaque));
    }
    if format == image::ImageFormat::Jpeg
        && max_side > 0
        && let Some(image) = jpeg_thumbnail::decode(bytes, limits, max_side)?
    {
        return Ok((image, true));
    }
    let image = match format {
        image::ImageFormat::Png => {
            let decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(bytes))?;
            decode_with(decoder, limits)?
        }
        image::ImageFormat::Bmp => {
            let decoder = image::codecs::bmp::BmpDecoder::new(std::io::Cursor::new(bytes))?;
            decode_with(decoder, limits)?
        }
        image::ImageFormat::Gif => {
            let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))?;
            decode_with(decoder, limits)?
        }
        image::ImageFormat::Ico => {
            let decoder = image::codecs::ico::IcoDecoder::new(std::io::Cursor::new(bytes))?;
            decode_with(decoder, limits)?
        }
        image::ImageFormat::Jpeg => {
            let decoder = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(bytes))?;
            decode_with(decoder, limits)?
        }
        image::ImageFormat::WebP => {
            let decoder = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(bytes))?;
            if decoder.has_animation() {
                return Err(image::ImageError::Unsupported(
                    image::error::UnsupportedError::from_format_and_kind(
                        image::ImageFormat::WebP.into(),
                        image::error::UnsupportedErrorKind::GenericFeature(
                            "animated WebP: use AnimatedImage::decode_webp".into(),
                        ),
                    ),
                ));
            }
            decode_with(decoder, limits)?
        }
        format => {
            return Err(image::ImageError::Unsupported(
                image::error::UnsupportedError::from_format_and_kind(
                    image::error::ImageFormatHint::Exact(format),
                    image::error::UnsupportedErrorKind::Format(
                        image::error::ImageFormatHint::Exact(format),
                    ),
                ),
            ));
        }
    };
    let opaque = !image.color().has_alpha();
    Ok((into_thumbnail(image, max_side), opaque))
}

fn into_thumbnail(image: image::DynamicImage, max_side: u32) -> image::RgbaImage {
    let source_size = [image.width(), image.height()];
    let Some(size @ [width, height]) =
        thumbnail_dimensions(source_size[0], source_size[1], max_side)
    else {
        return image.into_rgba8();
    };
    match image {
        // Supply opaque alpha while sampling, without allocating a full RGBA image.
        image::DynamicImage::ImageRgb8(rgb) => {
            thumbnail_box::resize::<3>(rgb.as_raw(), source_size, size)
                .unwrap_or_else(|| image::imageops::thumbnail(&OpaqueRgb(&rgb), width, height))
        }
        image => {
            let rgba = image.into_rgba8();
            thumbnail_box::resize::<4>(rgba.as_raw(), source_size, size)
                .unwrap_or_else(|| image::imageops::thumbnail(&rgba, width, height))
        }
    }
}

struct OpaqueRgb<'a>(&'a image::RgbImage);

impl image::GenericImageView for OpaqueRgb<'_> {
    type Pixel = image::Rgba<u8>;

    fn dimensions(&self) -> (u32, u32) {
        self.0.dimensions()
    }

    fn get_pixel(&self, x: u32, y: u32) -> Self::Pixel {
        let [r, g, b] = self.0.get_pixel(x, y).0;
        image::Rgba([r, g, b, 255])
    }
}

pub(super) fn decode_with(
    mut decoder: impl image::ImageDecoder,
    limits: DecodeLimits,
) -> image::ImageResult<image::DynamicImage> {
    let (width, height) = decoder.dimensions();
    limits.check_dimensions(width, height)?;
    let mut decoder_limits = image::Limits::default();
    decoder_limits.max_image_width = Some(limits.max_dimension);
    decoder_limits.max_image_height = Some(limits.max_dimension);
    decoder_limits.max_alloc = Some(limits.max_rgba_bytes);
    decoder.set_limits(decoder_limits)?;
    let orientation = decoder.orientation()?;
    let mut image = image::DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::{DecodeLimits, into_thumbnail, thumbnail_dimensions};
    use crate::image::{RasterImage, decode_bitmap_scaled_with_limits};
    use std::{hint::black_box, time::Instant};

    #[test]
    fn rgb_thumbnails_match_averaging_after_rgba_expansion() {
        for [width, height] in [[13, 29], [53, 19], [1, 255], [127, 1], [1600, 2100]] {
            let rgb = image::RgbImage::from_fn(width, height, |x, y| {
                image::Rgb([(x * 3 + y * 7) as u8, (x * y) as u8, (x ^ y) as u8])
            });
            let image = image::DynamicImage::ImageRgb8(rgb);
            let full = image.to_rgba8();
            for side in [1, 7, 12, 28, 52, 512] {
                let expected = match thumbnail_dimensions(width, height, side) {
                    Some([w, h]) => image::imageops::thumbnail(&full, w, h),
                    None => full.clone(),
                };
                assert_eq!(into_thumbnail(image.clone(), side), expected);
            }
        }
    }

    #[test]
    fn alpha_thumbnails_match_straight_alpha_reference() {
        let rgba = image::RgbaImage::from_fn(601, 397, |x, y| {
            image::Rgba([(x * 13 + y) as u8, (x * y) as u8, y as u8, (x ^ y) as u8])
        });
        for side in [1, 199, 300, 512, 600] {
            let [width, height] = thumbnail_dimensions(601, 397, side).unwrap();
            assert_eq!(
                into_thumbnail(image::DynamicImage::ImageRgba8(rgba.clone()), side),
                image::imageops::thumbnail(&rgba, width, height)
            );
        }
    }

    #[test]
    #[ignore = "manual CPU benchmark for alpha WebP thumbnails"]
    fn profile_transparent_webp_thumbnail() {
        let rgba = image::RgbaImage::from_fn(1024, 768, |x, y| {
            image::Rgba([120, (x + y) as u8, (x / 4 + y / 8) as u8, (x ^ y) as u8])
        });
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .encode(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        let mut elapsed = Vec::with_capacity(80);
        for round in 0..88 {
            let start = Instant::now();
            let bitmap =
                decode_bitmap_scaled_with_limits(&bytes, DecodeLimits::default(), 512).unwrap();
            if round >= 8 {
                elapsed.push(start.elapsed());
            }
            assert_eq!(bitmap.dimensions(), [512, 384]);
            black_box(bitmap);
        }
        elapsed.sort_unstable();
        eprintln!(
            "alpha WebP thumbnail: p50={:?} p95={:?}",
            elapsed[40], elapsed[76]
        );
    }

    #[test]
    #[ignore = "manual Release benchmark for JPEG thumbnail decoding"]
    fn profile_scaled_jpeg_thumbnail() {
        let rgb = image::RgbImage::from_fn(1536, 2048, |x, y| {
            image::Rgb([(x / 4) as u8, (y / 6) as u8, ((x + y) / 5) as u8])
        });
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .encode(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        let limits = DecodeLimits::default();
        let mut samples = [Vec::new(), Vec::new()];
        for round in 0..88 {
            for mode in if round % 2 == 0 { [0, 1] } else { [1, 0] } {
                let start = Instant::now();
                let thumbnail = if mode == 0 {
                    let decoder =
                        image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(&bytes))
                            .unwrap();
                    into_thumbnail(super::decode_with(decoder, limits).unwrap(), 512)
                } else {
                    super::pixels(&bytes, limits, 512).unwrap().0
                };
                let elapsed = start.elapsed();
                assert_eq!(black_box(thumbnail).dimensions(), (384, 512));
                if round >= 8 {
                    samples[mode].push(elapsed);
                }
            }
        }
        for (name, values) in ["full decode", "scaled IDCT"].into_iter().zip(&mut samples) {
            values.sort_unstable();
            eprintln!("{name}: p50={:?} p95={:?}", values[40], values[76]);
        }
    }

    #[test]
    #[ignore = "manual thumbnail decode benchmark"]
    fn profile_thumbnail_bitmap_handoff() {
        let (width, height) = (768, 1024);
        let pixels: Vec<_> = (0..width * height)
            .flat_map(|index| [(index % width) as u8, (index / width) as u8, 130])
            .collect();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode(&pixels, width, height, image::ExtendedColorType::Rgb8)
            .unwrap();
        let limits = DecodeLimits::default();
        let with_copy = || {
            let raster = RasterImage::decode_scaled_with_limits(&jpeg, limits, 512).unwrap();
            let image = &raster.brush().image;
            plico::Bitmap::from_rgba(image.width, image.height, raster.rgba().to_vec()).unwrap()
        };
        let direct = || decode_bitmap_scaled_with_limits(&jpeg, limits, 512).unwrap();
        assert_eq!(with_copy(), direct());

        let mut samples = [Vec::new(), Vec::new()];
        for round in 0..88 {
            for mode in if round % 2 == 0 { [0, 1] } else { [1, 0] } {
                let start = Instant::now();
                drop(black_box(if mode == 0 { with_copy() } else { direct() }));
                if round >= 8 {
                    samples[mode].push(start.elapsed());
                }
            }
        }
        for (name, values) in ["copy", "direct"].into_iter().zip(&mut samples) {
            values.sort_unstable();
            eprintln!("{name}: p50={:?} p95={:?}", values[40], values[76]);
        }
    }
}
