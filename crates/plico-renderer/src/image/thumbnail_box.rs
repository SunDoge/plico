//! Box-filter kernels shared by streamed and decoded thumbnail sources.

use std::ops::Range;

use super::BYTE_RECIPROCALS;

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
    let columns = windows(source_width, width)?;
    let rows = windows(source_height, height)?;
    let stride = source_width as usize * CHANNELS;
    let mut output = image::RgbaImage::new(width, height);

    // Unlike streamed PNG rows, a decoded image can be read by box.
    // Accumulate each output pixel locally and write it once.
    for (window, pixels) in rows
        .into_iter()
        .zip(output.as_mut().chunks_exact_mut(width as usize * 4))
    {
        let source_rows = source[window.start * stride..window.end * stride].chunks_exact(stride);
        for (pixel, column) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
            let mut sums = [0u64; CHANNELS];
            for row in source_rows.clone() {
                let bytes = &row[column.start * CHANNELS..column.end * CHANNELS];
                for sample in bytes.as_chunks::<CHANNELS>().0 {
                    sums[0] += u64::from(sample[0]);
                    sums[1] += u64::from(sample[1]);
                    sums[2] += u64::from(sample[2]);
                    if CHANNELS == 4 {
                        sums[3] += u64::from(sample[3]);
                    }
                }
            }
            let count = window.len() as u64 * column.len() as u64;
            let sums = average(sums, count);
            let alpha = if CHANNELS == 4 { sums[3] } else { 255 };
            *pixel = [sums[0], sums[1], sums[2], alpha];
        }
    }
    Some(output)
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
