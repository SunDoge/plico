use super::*;
use crate::image::RasterImage;
use image::codecs::png::PngDecoder;
use std::io::Cursor;

fn png_bytes(width: u32, height: u32, color: ColorType, transparent: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(color);
    if color == ColorType::Indexed {
        encoder.set_palette(vec![255, 0, 0, 0, 255, 0, 0, 0, 255]);
        if transparent {
            encoder.set_trns(vec![0, 119, 255]);
        }
    }
    let count = (width * height) as usize * color.samples();
    let samples: Vec<_> = (0..count)
        .map(|index| {
            if color == ColorType::Indexed {
                (index % 3) as u8
            } else {
                (index.wrapping_mul(61) ^ (index >> 7)) as u8
            }
        })
        .collect();
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&samples)
        .unwrap();
    bytes
}

fn reference(bytes: &[u8], side: u32) -> (RgbaImage, bool) {
    let decoder = PngDecoder::new(Cursor::new(bytes)).unwrap();
    let image = crate::image::decode::decode_with(decoder, DecodeLimits::default()).unwrap();
    let opaque = !image.color().has_alpha();
    let image = image.into_rgba8();
    let [width, height] = thumbnail_dimensions(image.width(), image.height(), side).unwrap();
    (image::imageops::thumbnail(&image, width, height), opaque)
}

#[test]
fn rows_match_full_decode_and_thumbnail() {
    let limits = DecodeLimits::default();
    for color in [
        ColorType::Grayscale,
        ColorType::GrayscaleAlpha,
        ColorType::Rgb,
        ColorType::Rgba,
        ColorType::Indexed,
    ] {
        for (width, height) in [(23, 41), (83, 57), (1, 43), (41, 1), (73, 73)] {
            let bytes = png_bytes(width, height, color, true);
            for side in [1, 7, 11, width.max(height) - 1] {
                assert_eq!(
                    decode(&bytes, limits, side).unwrap(),
                    reference(&bytes, side),
                    "{color:?}, {width}×{height} → {side}"
                );
            }
        }
    }
}

#[test]
fn limits_corrupt_data_and_orientation_follow_the_full_decoder() {
    let limits = DecodeLimits::default();
    let bytes = png_bytes(16, 12, ColorType::Rgba, true);
    assert!(decode(&bytes, limits, 16).is_none());
    assert!(RasterImage::decode_scaled_with_limits(&bytes[..bytes.len() / 2], limits, 4).is_err());
    for limits in [
        DecodeLimits {
            max_encoded_bytes: bytes.len() - 1,
            ..limits
        },
        DecodeLimits {
            max_dimension: 15,
            ..limits
        },
        DecodeLimits {
            max_rgba_bytes: 16 * 12 * 4 - 1,
            ..limits
        },
    ] {
        assert!(RasterImage::decode_scaled_with_limits(&bytes, limits, 4).is_err());
    }

    let mut bytes = Vec::new();
    let mut info = png::Info::with_size(16, 12);
    // TIFF little-endian orientation tag, rotate 90 degrees clockwise.
    info.exif_metadata = Some(
        b"II\x2A\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00\x00\x00\x00\x00\x00\x00"
            .as_slice()
            .into(),
    );
    png::Encoder::with_info(&mut bytes, info)
        .unwrap()
        .write_header()
        .unwrap()
        .write_image_data(&[75; 16 * 12])
        .unwrap();
    assert!(decode(&bytes, limits, 4).is_none());
    let image = RasterImage::decode_scaled_with_limits(&bytes, limits, 4).unwrap();
    assert_eq!(image.size(), [3., 4.]);
    assert_eq!(image.rgba(), reference(&bytes, 4).0.as_raw());
}

#[test]
#[ignore = "manual CPU decode benchmark"]
fn benchmark_png_thumbnail() {
    use std::time::Instant;

    let bytes = png_bytes(2000, 2000, ColorType::Rgba, true);
    let limits = DecodeLimits::default();
    for stream in [false, true, true, false] {
        let mut elapsed = Vec::new();
        for sample in 0..22 {
            let start = Instant::now();
            let result = if stream {
                decode(&bytes, limits, 200).unwrap()
            } else {
                reference(&bytes, 200)
            };
            std::hint::black_box(result);
            if sample >= 2 {
                elapsed.push(start.elapsed());
            }
        }
        elapsed.sort_unstable();
        eprintln!(
            "scanlines={stream} p50={:?} p95={:?}",
            elapsed[10], elapsed[19]
        );
    }
}
