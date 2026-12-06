//! Box-filter kernels shared by streamed and decoded thumbnail sources.

use std::ops::{AddAssign, Range};

use super::BYTE_RECIPROCALS;

const MAX_U16_ROWS: usize = u16::MAX as usize / u8::MAX as usize;
const RGB_ROW_SUM_BUDGET: usize = 16 * 1024;

pub(super) fn windows(input: u32, output: u32) -> Option<Vec<Range<usize>>> {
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

pub(super) fn resize<const CHANNELS: usize>(
    source: &[u8],
    [source_width, source_height]: [u32; 2],
    [width, height]: [u32; 2],
) -> Option<image::RgbaImage> {
    if width.checked_mul(2) == Some(source_width) && height.checked_mul(2) == Some(source_height) {
        let mut output = image::RgbaImage::new(width, height);
        resize_half::<CHANNELS>(source, &mut output);
        return Some(output);
    }
    let columns = windows(source_width, width)?;
    let rows = windows(source_height, height)?;
    let stride = source_width as usize * CHANNELS;
    let mut output = image::RgbaImage::new(width, height);

    if CHANNELS == 3
        && stride <= RGB_ROW_SUM_BUDGET / size_of::<u16>()
        && rows
            .iter()
            .all(|row| (3..=MAX_U16_ROWS).contains(&row.len()))
        && columns.iter().all(|column| column.len() >= 3)
    {
        resize_rgb_with_row_sums(source, stride, &rows, &columns, &mut output);
    } else if CHANNELS == 4
        && u64::from(source_width) * u64::from(source_height) <= u64::from(u32::MAX / 255)
    {
        resize_boxes::<CHANNELS, u32>(source, stride, &rows, &columns, &mut output);
    } else {
        resize_boxes::<CHANNELS, u64>(source, stride, &rows, &columns, &mut output);
    }
    Some(output)
}

fn resize_rgb_with_row_sums(
    source: &[u8],
    stride: usize,
    rows: &[Range<usize>],
    columns: &[Range<usize>],
    output: &mut image::RgbaImage,
) {
    let row_bytes = output.width() as usize * 4;
    let mut vertical = vec![0_u16; stride];
    for (row, output_row) in rows.iter().zip(output.as_mut().chunks_exact_mut(row_bytes)) {
        // Summing contiguous bytes first keeps the inner loop vectorizable
        // even when successive RGB boxes have different widths.
        vertical.fill(0);
        for src in source[row.start * stride..row.end * stride].chunks_exact(stride) {
            for (sum, &sample) in vertical.iter_mut().zip(src) {
                *sum += u16::from(sample);
            }
        }
        let vertical_pixels = vertical.as_chunks::<3>().0;
        for (pixel, column) in output_row.as_chunks_mut::<4>().0.iter_mut().zip(columns) {
            let mut sums = [0_u64; 3];
            for sample in &vertical_pixels[column.clone()] {
                for (sum, &value) in sums.iter_mut().zip(sample) {
                    *sum += u64::from(value);
                }
            }
            let [red, green, blue] = average(sums, row.len() as u64 * column.len() as u64);
            *pixel = [red, green, blue, 255];
        }
    }
}

fn resize_half<const CHANNELS: usize>(source: &[u8], output: &mut image::RgbaImage) {
    let width = output.width() as usize;
    let stride = width * CHANNELS * 2;
    for (rows, pixels) in source
        .chunks_exact(stride * 2)
        .zip(output.as_mut().chunks_exact_mut(width * 4))
    {
        let (top, bottom) = rows.split_at(stride);
        let top = top.as_chunks::<CHANNELS>().0.as_chunks::<2>().0;
        let bottom = bottom.as_chunks::<CHANNELS>().0.as_chunks::<2>().0;
        for ((pixel, [a, b]), [c, d]) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(top)
            .zip(bottom)
        {
            let channel = |i: usize| {
                ((u16::from(a[i]) + u16::from(b[i]) + u16::from(c[i]) + u16::from(d[i]) + 2) >> 2)
                    as u8
            };
            *pixel = [
                channel(0),
                channel(1),
                channel(2),
                if CHANNELS == 4 { channel(3) } else { 255 },
            ];
        }
    }
}

fn resize_boxes<const CHANNELS: usize, Sum: Copy + From<u8> + Into<u64> + AddAssign>(
    source: &[u8],
    stride: usize,
    rows: &[Range<usize>],
    columns: &[Range<usize>],
    output: &mut image::RgbaImage,
) {
    // Unlike streamed PNG rows, a decoded image can be read by box.
    // Accumulate each output pixel locally and write it once.
    let row_bytes = output.width() as usize * 4;
    for (window, pixels) in rows.iter().zip(output.as_mut().chunks_exact_mut(row_bytes)) {
        let source_rows = source[window.start * stride..window.end * stride].chunks_exact(stride);
        for (pixel, column) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(columns) {
            let mut sums = [Sum::from(0); CHANNELS];
            for row in source_rows.clone() {
                let bytes = &row[column.start * CHANNELS..column.end * CHANNELS];
                for sample in bytes.as_chunks::<CHANNELS>().0 {
                    sums[0] += Sum::from(sample[0]);
                    sums[1] += Sum::from(sample[1]);
                    sums[2] += Sum::from(sample[2]);
                    if CHANNELS == 4 {
                        sums[3] += Sum::from(sample[3]);
                    }
                }
            }
            let count = window.len() as u64 * column.len() as u64;
            let sums = average(sums.map(Into::into), count);
            let alpha = if CHANNELS == 4 { sums[3] } else { 255 };
            *pixel = [sums[0], sums[1], sums[2], alpha];
        }
    }
}

pub(super) fn sum_row<const CHANNELS: usize>(
    row: &[u8],
    columns: &[Range<usize>],
    sums: &mut [[u64; 4]],
) {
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
            if CHANNELS == 2 || CHANNELS == 4 {
                sum[3] += u64::from(pixel[CHANNELS - 1]);
            }
        }
    }
}

pub(super) fn write_row<const OPAQUE: bool>(
    pixels: &mut [u8],
    sums: &[[u64; 4]],
    columns: &[Range<usize>],
    source_rows: usize,
) {
    for ((pixel, sum), columns) in pixels
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(sums)
        .zip(columns)
    {
        let count = source_rows as u64 * columns.len() as u64;
        if OPAQUE {
            let [red, green, blue, _] = *sum;
            let [red, green, blue] = average([red, green, blue], count);
            *pixel = [red, green, blue, 255];
        } else {
            *pixel = average(*sum, count);
        }
    }
}

#[inline]
fn average<const CHANNELS: usize>(sums: [u64; CHANNELS], count: u64) -> [u8; CHANNELS] {
    let half = count / 2;
    if count < BYTE_RECIPROCALS.len() as u64 {
        let reciprocal = BYTE_RECIPROCALS[count as usize];
        sums.map(|sum| (((sum + half) * reciprocal) >> 24) as u8)
    } else if count.is_power_of_two() {
        let shift = count.trailing_zeros();
        sums.map(|sum| ((sum + half) >> shift) as u8)
    } else {
        sums.map(|sum| ((sum + half) / count) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_row_accumulation_matches_reference_at_the_u16_limit() {
        for height in [MAX_U16_ROWS as u32, MAX_U16_ROWS as u32 + 1] {
            let rgb = image::RgbImage::from_fn(8, height, |x, y| {
                image::Rgb([255, (113 * x + y) as u8, (x ^ y) as u8])
            });
            let reference = image::DynamicImage::ImageRgb8(rgb.clone()).into_rgba8();
            assert_eq!(
                resize::<3>(rgb.as_raw(), [8, height], [2, 1]).unwrap(),
                image::imageops::thumbnail(&reference, 2, 1)
            );
        }
    }

    #[test]
    fn half_size_matches_reference_for_rgb_and_straight_alpha() {
        for [width, height] in [[2, 2], [2, 14], [46, 38], [30, 2]] {
            let source = [width, height];
            let target = [width / 2, height / 2];
            let rgba = image::RgbaImage::from_fn(width, height, |x, y| {
                image::Rgba([
                    (x * 71 + y) as u8,
                    (x * y) as u8,
                    (y * 121) as u8,
                    (x ^ y) as u8,
                ])
            });
            assert_eq!(
                resize::<4>(rgba.as_raw(), source, target).unwrap(),
                image::imageops::thumbnail(&rgba, target[0], target[1])
            );
            let rgb = image::RgbImage::from_fn(width, height, |x, y| {
                let [red, green, blue, _] = rgba.get_pixel(x, y).0;
                image::Rgb([red, green, blue])
            });
            let opaque = image::DynamicImage::ImageRgb8(rgb.clone()).into_rgba8();
            assert_eq!(
                resize::<3>(rgb.as_raw(), source, target).unwrap(),
                image::imageops::thumbnail(&opaque, target[0], target[1])
            );
        }
    }

    #[test]
    #[ignore = "release microbenchmark"]
    fn profile_decoded_thumbnail_boxes() {
        use std::{hint::black_box, time::Instant};

        fn profile<const CHANNELS: usize>(source: [u32; 2], output: [u32; 2]) {
            let len = source[0] as usize * source[1] as usize * CHANNELS;
            let pixels: Vec<_> = (0..len).map(|i| ((i * 13) ^ (i / 227)) as u8).collect();
            let mut samples = Vec::with_capacity(60);
            let mut digest = 0_u64;
            for trial in 0..68 {
                let start = Instant::now();
                let image = resize::<CHANNELS>(black_box(&pixels), source, output).unwrap();
                if trial >= 8 {
                    samples.push(start.elapsed());
                }
                if trial == 67 {
                    for &byte in image.as_raw() {
                        digest = digest.rotate_left(7) ^ u64::from(byte);
                    }
                }
                black_box(image);
            }
            samples.sort_unstable();
            eprintln!(
                "{CHANNELS} channels {source:?} to {output:?}: p50 {:?}, digest {digest:x}",
                samples[30]
            );
        }

        profile::<3>([768, 1024], [384, 512]);
        profile::<3>([1600, 2100], [390, 512]);
        profile::<4>([2400, 1950], [512, 416]);
    }

    #[test]
    fn averaged_channels_match_integer_reference_including_large_boxes() {
        for count in [1, 2, 3, 16, 25, (u32::MAX as u64 / 255) + 2, 1 << 24] {
            let columns = 0..count as usize;
            let columns = std::slice::from_ref(&columns);
            let sums = [[count * 255 / 2, count * 128, count, count * 193]];
            let mut pixel = [0; 4];
            write_row::<false>(&mut pixel, &sums, columns, 1);
            let expected = sums[0].map(|value| ((value + count / 2) / count) as u8);
            assert_eq!(pixel, expected);
            write_row::<true>(&mut pixel, &sums, columns, 1);
            assert_eq!(&pixel[..3], &expected[..3]);
            assert_eq!(pixel[3], 255);
        }
    }
    #[test]
    fn table_matches_rounded_division_at_every_byte_boundary() {
        for count in 1..BYTE_RECIPROCALS.len() as u64 {
            let columns = 0..count as usize;
            let columns = std::slice::from_ref(&columns);
            for value in 1..=255 {
                let threshold = value * count - count / 2;
                let sums = [[threshold - 1, threshold, threshold + 1, count * 255]];
                let mut pixel = [0; 4];
                write_row::<false>(&mut pixel, &sums, columns, 1);
                assert_eq!(pixel, sums[0].map(|sum| ((sum + count / 2) / count) as u8));
            }
        }
    }
}
