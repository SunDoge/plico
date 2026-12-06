//! Scanline thumbnail path inspired by MyGO a127c6d2ba96a5443950472740f4ba1a1f742f27.
//! Keep Plico's existing straight-alpha box averages and PNG decoder semantics.

use super::thumbnail_box::{sum_row, windows, write_row};
use super::{DecodeLimits, thumbnail_dimensions};
use image::RgbaImage;
use png::{BitDepth, ColorType, Transformations};
use std::ops::Range;

pub(super) fn decode(
    bytes: &[u8],
    limits: DecodeLimits,
    max_side: u32,
) -> Option<(RgbaImage, bool)> {
    let mut decoder = png::Decoder::new_with_limits(
        std::io::Cursor::new(bytes),
        png::Limits {
            bytes: usize::try_from(limits.max_rgba_bytes).unwrap_or(usize::MAX),
        },
    );
    decoder.set_ignore_text_chunk(false);
    decoder.set_transformations(Transformations::EXPAND);
    let header = decoder.read_header_info().ok()?;
    let (width, height) = header.size();
    limits.check_dimensions(width, height).ok()?;
    let [output_width, output_height] = thumbnail_dimensions(width, height, max_side)?;
    if header.interlaced || header.bit_depth == BitDepth::Sixteen {
        return None;
    }
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    if info.animation_control.is_some() || info.exif_metadata.is_some() {
        return None;
    }
    let (color, depth) = reader.output_color_type();
    if depth != BitDepth::Eight {
        return None;
    }

    let columns = windows(width, output_width)?;
    let rows = windows(height, output_height)?;
    // Floating-point boundaries can overlap by one source row. Keep the
    // last decoded row around so both windows see the same pixels.
    if rows.windows(2).any(|pair| pair[0].end > pair[1].start + 1) {
        return None;
    }

    type AccumulateRow = fn(&[u8], &[Range<usize>], &mut [[u64; 4]]);
    let (opaque, accumulate): (_, AccumulateRow) = match color {
        ColorType::Grayscale => (true, sum_row::<1>),
        ColorType::GrayscaleAlpha => (false, sum_row::<2>),
        ColorType::Rgb => (true, sum_row::<3>),
        ColorType::Rgba => (false, sum_row::<4>),
        ColorType::Indexed => return None,
    };
    let mut output = RgbaImage::new(output_width, output_height);
    let mut sums = vec![[0; 4]; output_width as usize];
    let mut row = vec![0; reader.output_line_size(width)?];
    let mut next_source_y = 0;
    for (window, pixels) in rows
        .into_iter()
        .zip(output.as_mut().chunks_exact_mut(output_width as usize * 4))
    {
        sums.fill([0; 4]);
        for source_y in window.clone() {
            while next_source_y <= source_y {
                reader.read_row(&mut row).ok()??;
                next_source_y += 1;
            }
            accumulate(&row, &columns, &mut sums);
        }
        if opaque {
            write_row::<true>(pixels, &sums, &columns, window.len());
        } else {
            write_row::<false>(pixels, &sums, &columns, window.len());
        }
    }
    // Complete IDAT decoding and validation even if a rounding gap left an
    // unused row. Use the same end-of-frame boundary as png::Reader::next_frame.
    while reader.read_row(&mut row).ok()?.is_some() {}
    Some((output, opaque))
}

#[cfg(test)]
mod tests;
