//! Single-channel versions of resvg 0.48.1's Gaussian approximations.
//! See licenses/resvg-MIT.txt (revision 68b14c4c, crates/resvg/src/filter).
//! Keep its crossover and quantization so the rim stays stable across sizes.

pub(super) fn apply(alpha: &mut [u8], width: usize, sx: f32, sy: f32) {
    let height = alpha.len() / width;
    if sx.max(sy) >= 2. {
        let mut scratch = vec![0; alpha.len()];
        for (rx, ry) in radii(sx).into_iter().zip(radii(sy)) {
            box_pass(alpha, &mut scratch, height, ry);
            box_pass(&scratch, alpha, width, rx);
        }
    } else {
        let mut buf = alpha
            .iter()
            .map(|a| f64::from(*a) / 255.)
            .collect::<Vec<_>>();
        let norm = recursive(&mut buf, width, 1, sx) * recursive(&mut buf, height, width, sy);
        for (dst, value) in alpha.iter_mut().zip(buf) {
            *dst = (value * norm * 255.) as u8;
        }
    }
}

fn radii(sigma: f32) -> [usize; 5] {
    let variance = 12. * sigma * sigma;
    let small = (((variance / 5.).sqrt() + 1.) as usize - 1) / 2;
    let width = (2 * small + 1) as f32;
    let count =
        ((5. * (width * width + 4. * width + 3.) - variance) / (4. * width + 4.)).round() as usize;
    std::array::from_fn(|i| small + usize::from(i >= count))
}

// Read columns and write rows; the second pass transposes back.
// Samples outside the filter rectangle are transparent, even for opaque edges.
fn box_pass(src: &[u8], dst: &mut [u8], length: usize, radius: usize) {
    let stride = src.len() / length;
    let divisor = (2 * radius + 1) as u32;
    for (x, line) in dst.chunks_exact_mut(length).enumerate() {
        let mut sum = radius as u32;
        for i in 0..radius.min(length) {
            sum += u32::from(src[i * stride + x]);
        }
        for (i, out) in line.iter_mut().enumerate() {
            if i + radius < length {
                sum += u32::from(src[(i + radius) * stride + x]);
            }
            if i > radius {
                sum -= u32::from(src[(i - radius - 1) * stride + x]);
            }
            *out = (sum / divisor) as u8;
        }
    }
}

// Four forward/backward IIR passes per axis (Alvarez and Mazorra).
fn recursive(data: &mut [f64], length: usize, step: usize, sigma: f32) -> f64 {
    if sigma < 0.05 {
        return 1.;
    }
    let lambda = f64::from(sigma).powi(2) / 8.;
    let k = 2. * lambda / (1. + 2. * lambda + (1. + 4. * lambda).sqrt());
    for line in data.chunks_exact_mut(length * step) {
        for _ in 0..4 {
            for i in step..line.len() {
                line[i] += k * line[i - step];
            }
            for i in (step..line.len()).rev() {
                line[i - step] += k * line[i];
            }
        }
    }
    (k / lambda).powi(4)
}
