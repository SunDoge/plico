//! Decoded, reusable raster images for retained scene painting.

#![warn(missing_docs)]

mod png_thumbnail;

use std::sync::Arc;

use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};

/// Convert premultiplied RGBA8 pixels to straight alpha in place.
#[inline]
pub fn unpremultiply_rgba8(pixels: &mut [u8]) {
    // Round each reciprocal up. A channel numerator is at most 65,152,
    // so the excess introduced by the multiply is less than 1 / 255.
    // That's below the distance from any non-integer quotient to the next integer.
    const RECIPROCALS: [u64; 256] = {
        let mut values = [0; 256];
        let mut alpha = 1;
        while alpha < values.len() {
            values[alpha] = (1_u64 << 24).div_ceil(alpha as u64);
            alpha += 1;
        }
        values
    };
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = usize::from(pixel[3]);
        if alpha == 0 {
            pixel.fill(0);
            continue;
        }
        if alpha == 255 {
            continue;
        }
        let reciprocal = RECIPROCALS[alpha];
        for channel in &mut pixel[..3] {
            let numerator = u64::from(*channel) * 255 + (alpha / 2) as u64;
            *channel = ((numerator * reciprocal) >> 24).min(255) as u8;
        }
    }
}

/// Decode policy. Exceeding a limit returns an error; pixels are never reduced.
#[derive(Clone, Copy, Debug)]
pub struct DecodeLimits {
    /// Encoded input size, checked before opening the decoder.
    pub max_encoded_bytes: usize,
    /// Largest accepted width or height (also compatible with renderer u16 dimensions).
    pub max_dimension: u32,
    /// Maximum RGBA output size. Decoder scratch allocations may use extra memory.
    pub max_rgba_bytes: u64,
}
impl Default for DecodeLimits {
    fn default() -> Self {
        Self {
            max_encoded_bytes: 64 * 1024 * 1024,
            max_dimension: 16384,
            max_rgba_bytes: 256 * 1024 * 1024,
        }
    }
}
impl DecodeLimits {
    pub(crate) fn check_input(self, bytes: &[u8]) -> image::ImageResult<()> {
        if bytes.len() > self.max_encoded_bytes {
            return Err(memory_limit());
        }
        Ok(())
    }
    pub(crate) fn check_dimensions(self, width: u32, height: u32) -> image::ImageResult<u64> {
        if width == 0
            || height == 0
            || width > self.max_dimension.min(u16::MAX as u32)
            || height > self.max_dimension.min(u16::MAX as u32)
        {
            return Err(image::ImageError::Limits(
                image::error::LimitError::from_kind(image::error::LimitErrorKind::DimensionError),
            ));
        }
        let bytes = u64::from(width) * u64::from(height) * 4;
        if bytes > self.max_rgba_bytes {
            return Err(memory_limit());
        }
        Ok(bytes)
    }
}
pub(crate) fn memory_limit() -> image::ImageError {
    image::ImageError::Limits(image::error::LimitError::from_kind(
        image::error::LimitErrorKind::InsufficientMemory,
    ))
}

fn thumbnail_dimensions(width: u32, height: u32, max_side: u32) -> Option<[u32; 2]> {
    let longest = u64::from(width.max(height));
    let max_side = u64::from(max_side);
    if max_side == 0 || max_side >= longest {
        return None;
    }
    let scaled = |side| (u64::from(side) * max_side / longest).max(1) as u32;
    Some([scaled(width), scaled(height)])
}

/// A decoded RGBA image retained by the host and shared by every node using it.
#[derive(Clone, Debug)]
pub struct RasterImage {
    pub(crate) placement: plico::ImagePlacement,
    pub(crate) blend: Option<std::sync::Arc<crate::style::PictureBlend>>,
    brush: ImageBrush,
    size: [f32; 2],
    byte_len: usize,
}

impl RasterImage {
    /// Decode a supported raster format by content, with dimensions bounded
    /// before allocating decoded pixels for untrusted sources.
    pub fn decode(bytes: &[u8]) -> Result<Self, image::ImageError> {
        Self::decode_with_limits(bytes, DecodeLimits::default())
    }

    /// Decode full resolution using an explicit resource budget. Animated WebP
    /// must use `AnimatedImage::decode_webp` rather than silently losing frames.
    pub fn decode_with_limits(bytes: &[u8], limits: DecodeLimits) -> image::ImageResult<Self> {
        Self::decode_scaled_with_limits(bytes, limits, 0)
    }

    /// Decode within the original safety limits, then retain a proportional thumbnail.
    /// A zero side keeps the original dimensions. Small images are never enlarged.
    pub fn decode_scaled_with_limits(
        bytes: &[u8],
        limits: DecodeLimits,
        max_side: u32,
    ) -> image::ImageResult<Self> {
        limits.check_input(bytes)?;
        let format = image::guess_format(bytes)?;
        if format == image::ImageFormat::Png
            && max_side > 0
            && let Some((image, opaque)) = png_thumbnail::decode(bytes, limits, max_side)
        {
            return Ok(Self::from_decoded(image, opaque));
        }
        let (image, opaque) = match format {
            image::ImageFormat::Png => {
                let decoder = image::codecs::png::PngDecoder::new(std::io::Cursor::new(bytes))?;
                Self::decode_with(decoder, limits)?
            }
            image::ImageFormat::Bmp => {
                let decoder = image::codecs::bmp::BmpDecoder::new(std::io::Cursor::new(bytes))?;
                Self::decode_with(decoder, limits)?
            }
            image::ImageFormat::Gif => {
                let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))?;
                Self::decode_with(decoder, limits)?
            }
            image::ImageFormat::Ico => {
                let decoder = image::codecs::ico::IcoDecoder::new(std::io::Cursor::new(bytes))?;
                Self::decode_with(decoder, limits)?
            }
            image::ImageFormat::Jpeg => {
                let decoder = image::codecs::jpeg::JpegDecoder::new(std::io::Cursor::new(bytes))?;
                Self::decode_with(decoder, limits)?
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
                Self::decode_with(decoder, limits)?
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
        let (width, height) = image.dimensions();
        let image = if let Some([width, height]) = thumbnail_dimensions(width, height, max_side) {
            image::imageops::thumbnail(&image, width, height)
        } else {
            image
        };
        Ok(Self::from_decoded(image, opaque))
    }

    fn from_decoded(image: image::RgbaImage, opaque: bool) -> Self {
        let mut raster = Self::from_rgba(image);
        if opaque {
            // The decoder supplied no alpha channel. RGBA expansion fills it
            // with 255, so these bytes already satisfy premultiplied alpha.
            raster.brush.image.alpha_type = ImageAlphaType::AlphaPremultiplied;
        }
        raster
    }

    fn decode_with(
        mut decoder: impl image::ImageDecoder,
        limits: DecodeLimits,
    ) -> image::ImageResult<(image::RgbaImage, bool)> {
        let (width, height) = decoder.dimensions();
        limits.check_dimensions(width, height)?;
        let mut decoder_limits = image::Limits::default();
        decoder_limits.max_image_width = Some(limits.max_dimension);
        decoder_limits.max_image_height = Some(limits.max_dimension);
        decoder_limits.max_alloc = Some(limits.max_rgba_bytes);
        decoder.set_limits(decoder_limits)?;
        let orientation = decoder.orientation()?;
        let mut image = image::DynamicImage::from_decoder(decoder)?;
        let opaque = !image.color().has_alpha();
        image.apply_orientation(orientation);
        Ok((image.into_rgba8(), opaque))
    }

    /// Generate a separate aspect-preserving thumbnail; never mutates the source
    /// and never enlarges it. Lanczos3 is used only for this explicit resampling.
    pub fn thumbnail(&self, width: u32, height: u32) -> image::ImageResult<Self> {
        if width == 0 || height == 0 {
            return Err(image::ImageError::Parameter(
                image::error::ParameterError::from_kind(
                    image::error::ParameterErrorKind::DimensionMismatch,
                ),
            ));
        }
        let data = &self.brush.image;
        let rgba = image::RgbaImage::from_raw(data.width, data.height, self.rgba().to_vec())
            .expect("validated RGBA image");
        Ok(Self::from_rgba(
            image::DynamicImage::ImageRgba8(rgba)
                .resize(
                    width.min(data.width),
                    height.min(data.height),
                    image::imageops::FilterType::Lanczos3,
                )
                .into_rgba8(),
        ))
    }

    /// Select a sampling hint without modifying decoded pixels or resource identity.
    pub fn with_quality(mut self, quality: peniko::ImageQuality) -> Self {
        self.brush.sampler.quality = quality;
        self
    }

    /// Borrow original decoded, straight-alpha RGBA8 pixels for CPU work such as OCR.
    pub fn rgba(&self) -> &[u8] {
        self.brush.image.data.data()
    }

    /// Share an immutable framework RGBA8 frame without decoding or copying it.
    pub fn from_bitmap(bitmap: &plico::Bitmap) -> Self {
        let [width, height] = bitmap.dimensions();
        let data = ImageData {
            data: bitmap.pixel_blob(),
            format: ImageFormat::Rgba8,
            alpha_type: if bitmap.opaque() {
                ImageAlphaType::AlphaPremultiplied
            } else {
                ImageAlphaType::Alpha
            },
            width,
            height,
        };
        Self {
            placement: Default::default(),
            blend: None,
            brush: ImageBrush::new(data),
            size: [width as f32, height as f32],
            byte_len: bitmap.pixels().len(),
        }
    }
    /// Build a renderer image from already decoded RGBA pixels.
    pub fn from_rgba(rgba: image::RgbaImage) -> Self {
        let (width, height) = rgba.dimensions();
        let byte_len = rgba.len();
        let data = ImageData {
            data: Blob::new(Arc::new(rgba.into_raw())),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width,
            height,
        };
        Self {
            placement: Default::default(),
            blend: None,
            brush: ImageBrush::new(data),
            size: [width as f32, height as f32],
            byte_len,
        }
    }

    /// Borrow the retained backend-neutral image brush.
    pub fn brush(&self) -> &ImageBrush {
        &self.brush
    }

    /// Full decoded `[width, height]` after orientation normalization.
    pub fn size(&self) -> [f32; 2] {
        self.size
    }

    /// Number of decoded RGBA bytes retained by this image.
    pub fn byte_len(&self) -> usize {
        self.byte_len
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder as _;

    #[test]
    fn decodes_png_into_a_reusable_vello_brush() {
        let mut encoded = Vec::new();
        image::codecs::png::PngEncoder::new(&mut encoded)
            .write_image(
                &[255, 0, 0, 255, 0, 255, 0, 255],
                2,
                1,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        let image = RasterImage::decode(&encoded).unwrap();
        assert_eq!(image.size(), [2.0, 1.0]);
        assert_eq!(image.brush().image.data.data().len(), 8);
        assert_eq!(image.brush().image.alpha_type, ImageAlphaType::Alpha);
        for (side, expected) in [(1, [1., 1.]), (3, [2., 1.])] {
            let thumbnail =
                RasterImage::decode_scaled_with_limits(&encoded, DecodeLimits::default(), side)
                    .unwrap();
            assert_eq!(thumbnail.size(), expected);
        }
    }

    #[test]
    fn full_resolution_is_preserved_and_thumbnail_is_explicit() {
        let mut encoded = Vec::new();
        image::codecs::png::PngEncoder::new(&mut encoded)
            .write_image(
                &vec![0; 1140 * 1140 * 4],
                1140,
                1140,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        assert_eq!(
            RasterImage::decode(&encoded).unwrap().size(),
            [1140.0, 1140.0]
        );
        let full = RasterImage::decode(&encoded).unwrap();
        assert_eq!(full.thumbnail(256, 128).unwrap().size(), [128., 128.]);
        assert_eq!(full.thumbnail(2000, 2000).unwrap().size(), [1140., 1140.]);
        assert_eq!(full.size(), [1140., 1140.]);
        assert!(full.thumbnail(0, 20).is_err());
    }

    #[test]
    fn decodes_bmp_and_the_first_gif_frame() {
        let mut bmp = Vec::new();
        image::codecs::bmp::BmpEncoder::new(&mut bmp)
            .write_image(&[255, 0, 0], 1, 1, image::ExtendedColorType::Rgb8)
            .unwrap();
        let mut gif = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut gif);
            for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
                encoder
                    .encode_frame(image::Frame::new(image::RgbaImage::from_pixel(
                        1,
                        1,
                        image::Rgba(color),
                    )))
                    .unwrap();
            }
        }
        for bytes in [bmp, gif] {
            let decoded = RasterImage::decode(&bytes).unwrap();
            assert_eq!(decoded.rgba(), &[255, 0, 0, 255]);
        }
    }

    #[test]
    fn decodes_ico_by_content_instead_of_url_extension() {
        let mut encoded = Vec::new();
        image::codecs::ico::IcoEncoder::new(&mut encoded)
            .write_image(&[255, 0, 0, 255], 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        let image = RasterImage::decode(&encoded).unwrap();
        assert_eq!(image.size(), [1.0, 1.0]);
    }

    #[test]
    fn decodes_jpeg_by_content() {
        let mut encoded = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut encoded)
            .write_image(&[255, 0, 0], 1, 1, image::ExtendedColorType::Rgb8)
            .unwrap();
        let image = RasterImage::decode(&encoded).unwrap();
        assert_eq!(image.size(), [1.0, 1.0]);
        assert_eq!(image.rgba()[3], 255);
        assert_eq!(
            image.brush().image.alpha_type,
            ImageAlphaType::AlphaPremultiplied
        );
    }

    #[test]
    fn decodes_webp_by_content() {
        let mut encoded = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut encoded)
            .write_image(&[255, 0, 0, 255], 1, 1, image::ExtendedColorType::Rgba8)
            .unwrap();
        assert_eq!(RasterImage::decode(&encoded).unwrap().size(), [1.0, 1.0]);
    }
    #[test]
    fn budgets_fail_explicitly_and_ocr_sized_images_keep_their_pixels() {
        let rgba = image::RgbaImage::from_fn(2304, 2048, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 127, 255])
        });
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(rgba.as_raw(), 2304, 2048, image::ExtendedColorType::Rgba8)
            .unwrap();
        let decoded = RasterImage::decode(&bytes).unwrap();
        assert_eq!(decoded.size(), [2304., 2048.]);
        assert_eq!(decoded.rgba(), rgba.as_raw());
        for limits in [
            DecodeLimits {
                max_dimension: 1024,
                ..Default::default()
            },
            DecodeLimits {
                max_rgba_bytes: 1024,
                ..Default::default()
            },
            DecodeLimits {
                max_encoded_bytes: 1,
                ..Default::default()
            },
        ] {
            assert!(matches!(
                RasterImage::decode_with_limits(&bytes, limits),
                Err(image::ImageError::Limits(_))
            ));
        }
    }
    #[test]
    fn exif_orientation_is_applied_without_resampling() {
        let mut exif = b"II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00\x00\x00\x00\x00\x00\x00".to_vec();
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::png::PngEncoder::new(&mut bytes);
        encoder
            .set_exif_metadata(std::mem::take(&mut exif))
            .unwrap();
        encoder
            .write_image(
                &[255, 0, 0, 255, 0, 255, 0, 255],
                2,
                1,
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        let decoded = RasterImage::decode(&bytes).unwrap();
        assert_eq!(decoded.size(), [1., 2.]);
        assert_eq!(decoded.rgba(), &[255, 0, 0, 255, 0, 255, 0, 255]);
    }

    #[test]
    fn reciprocal_unpremultiplication_matches_rounded_division() {
        for alpha in 0..=255_u8 {
            for component in 0..=255_u8 {
                let expected = (u32::from(component) * 255 + u32::from(alpha) / 2)
                    .checked_div(u32::from(alpha))
                    .unwrap_or(0)
                    .min(255) as u8;
                let mut pixel = [component, component, component, alpha];
                unpremultiply_rgba8(&mut pixel);
                assert_eq!(pixel, [expected, expected, expected, alpha]);
            }
        }
    }
}
