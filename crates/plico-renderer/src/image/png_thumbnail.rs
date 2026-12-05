//! Scanline thumbnail path inspired by MyGO a127c6d2ba96a5443950472740f4ba1a1f742f27.
//! Keep Plico's existing straight-alpha box averages and PNG decoder semantics.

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
        for ((pixel, sum), columns) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(&sums)
            .zip(&columns)
        {
            let count = window.len() as u64 * columns.len() as u64;
            for (channel, sum) in pixel.iter_mut().zip(sum) {
                *channel = ((sum + count / 2) / count) as u8;
            }
        }
    }
    // Complete IDAT decoding and validation even if a rounding gap left an
    // unused row. Use the same end-of-frame boundary as png::Reader::next_frame.
    while reader.read_row(&mut row).ok()?.is_some() {}
    Some((output, opaque))
}

fn windows(input: u32, output: u32) -> Option<Vec<Range<usize>>> {
    let ratio = input as f32 / output as f32;
    (0..output)
        .map(|index| {
            let offset = index as f32 * ratio;
            let start = (offset.ceil() as u32).min(input - 1);
            let end = ((offset + ratio).ceil() as u32).clamp(start, input);
            (start < end).then_some(start as usize..end as usize)
        })
        .collect()
}

fn sum_row<const CHANNELS: usize>(row: &[u8], columns: &[Range<usize>], sums: &mut [[u64; 4]]) {
    for (window, sum) in columns.iter().zip(sums) {
        let bytes = &row[window.start * CHANNELS..window.end * CHANNELS];
        for pixel in bytes.as_chunks::<CHANNELS>().0 {
            let red = u64::from(pixel[0]);
            sum[0] += red;
            sum[1] += if CHANNELS >= 3 {
                u64::from(pixel[1])
            } else {
                red
            };
            sum[2] += if CHANNELS >= 3 {
                u64::from(pixel[2])
            } else {
                red
            };
            sum[3] += if CHANNELS == 2 || CHANNELS == 4 {
                u64::from(pixel[CHANNELS - 1])
            } else {
                255
            };
        }
    }
}

#[cfg(test)]
mod tests;
