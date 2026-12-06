use super::MAX_RESAMPLE_REACH;
use std::{
    f64::consts::{PI, TAU},
    sync::LazyLock,
};

const REACH: usize = 32;
const CUTOFF: f64 = 22_000. / 48_000.;
const BETA: f64 = 7.857;
const RESOLUTION: usize = 256;
const PHASES: usize = 128;
const MAX_WEIGHTS: usize = 2 * PHASES * REACH + 2 * PHASES + 4 * MAX_RESAMPLE_REACH + 4;

#[derive(Default)]
pub(super) struct Bank {
    step: f64,
    pub(super) reach: usize,
    phases: usize,
    // Each entry holds a weight and the difference to its neighbor one phase later.
    weights: Vec<[f32; 2]>,
}

impl Bank {
    pub(super) fn set(&mut self, step: f64) {
        if step == self.step {
            return;
        }
        self.step = step;
        self.reach = ((REACH as f64 * step).ceil() as usize).min(MAX_RESAMPLE_REACH);
        self.phases = (PHASES as f64 / step).ceil() as usize;
        if self.weights.is_empty() {
            self.weights.reserve_exact(MAX_WEIGHTS);
        }
        let taps = 2 * self.reach;
        self.weights.resize((self.phases + 1) * taps, [0.; 2]);
        for (phase, row) in self.weights.chunks_exact_mut(taps).enumerate() {
            kernel(row, self.reach, step, phase as f64 / self.phases as f64);
        }
        for i in 0..self.phases * taps {
            self.weights[i][1] = self.weights[i + taps][0] - self.weights[i][0];
        }
    }

    fn phase_weights(&self, phase: f64) -> (&[[f32; 2]], f32) {
        let position = phase * self.phases as f64;
        let index = position as usize;
        let fraction = (position - index as f64) as f32;
        let taps = 2 * self.reach;
        (&self.weights[index * taps..(index + 1) * taps], fraction)
    }

    pub(super) fn sample(&self, phase: f64, mut frame: impl FnMut(i32) -> [f32; 2]) -> [f32; 2] {
        let (weights, fraction) = self.phase_weights(phase);
        let mut output = [0.; 2];
        for (i, &[base, delta]) in weights.iter().enumerate() {
            let sample = frame(i as i32 + 1 - self.reach as i32);
            let weight = base + fraction * delta;
            output[0] += sample[0] * weight;
            output[1] += sample[1] * weight;
        }
        output
    }

    pub(super) fn sample_mono(&self, phase: f64, mut frame: impl FnMut(i32) -> f32) -> f32 {
        let (weights, fraction) = self.phase_weights(phase);
        let mut output = 0.;
        // MyGO's mono convolution computes one channel before panning.
        for (i, &[base, delta]) in weights.iter().enumerate() {
            let sample = frame(i as i32 + 1 - self.reach as i32);
            output += sample * (base + fraction * delta);
        }
        output
    }
}

fn kernel(row: &mut [[f32; 2]], reach: usize, step: f64, phase: f64) {
    let first = 1. - reach as f64 - phase;
    let mut sum = 0.;
    if step <= MAX_RESAMPLE_REACH as f64 / REACH as f64 {
        let table = &*SINC;
        let dx = RESOLUTION as f64 / step;
        for (i, tap) in row.iter_mut().enumerate() {
            let x = (first + i as f64).abs() * dx;
            let index = x as usize;
            let h = f64::from(table[index][0]) + (x - index as f64) * f64::from(table[index][1]);
            tap[0] = h as f32;
            sum += h;
        }
    } else {
        // Once the window reaches its bound, lower the cutoff to accommodate
        // the wider transition band. Compute cycles/source-frame directly so
        // even a very large finite step cannot overflow an intermediate product.
        let half = (0.5 - CUTOFF) * REACH as f64 / MAX_RESAMPLE_REACH as f64;
        let omega = TAU * (0.5 / step - half).max(half);
        let (sine, cosine) = omega.sin_cos();
        let (mut s, mut c) = (omega * first).sin_cos();
        let window = &*WINDOW;
        let end = window.len() - 1;
        let scale = end as f64 / reach as f64;
        for (i, tap) in row.iter_mut().enumerate() {
            let d = first + i as f64;
            let u = d.abs() * scale;
            let index = u as usize;
            let mut h = 0.;
            if index < end {
                h = window[index] + (u - index as f64) * (window[index + 1] - window[index]);
                if (omega * d).abs() > 1e-9 {
                    h *= s / (omega * d);
                }
            }
            tap[0] = h as f32;
            sum += h;
            (s, c) = (s * cosine + c * sine, c * cosine - s * sine);
        }
    }
    // Unit DC gain at every phase is also preserved under interpolation.
    for tap in row {
        tap[0] = (f64::from(tap[0]) / sum) as f32;
    }
}

static SINC: LazyLock<Vec<[f32; 2]>> = LazyLock::new(|| {
    let n = REACH * RESOLUTION;
    let mut table = vec![[0.; 2]; n + 2 * RESOLUTION];
    let mut next = 0.;
    for i in (0..=n).rev() {
        let x = i as f64 / RESOLUTION as f64;
        let a = PI * 2. * CUTOFF * x;
        let h = if i == 0 { 1. } else { a.sin() / a } * kaiser(x / REACH as f64);
        table[i] = [h as f32, (next - h) as f32];
        next = h;
    }
    table
});
static WINDOW: LazyLock<[f64; 1025]> =
    LazyLock::new(|| std::array::from_fn(|i| kaiser(i as f64 / 1024.)));
fn kaiser(x: f64) -> f64 {
    bessel0(BETA * (1. - x * x).max(0.).sqrt()) / bessel0(BETA)
}
fn bessel0(x: f64) -> f64 {
    let (mut sum, mut term) = (1., 1.);
    for k in 1.. {
        let ratio = x / (2. * f64::from(k));
        term *= ratio * ratio;
        sum += term;
        if term <= 1e-12 * sum {
            break;
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::Bank;

    #[test]
    fn mono_filter_matches_two_identical_stereo_channels() {
        let mut bank = Bank::default();
        let frame = |offset: i32| (offset as f32 * 0.03).sin();
        for step in [1.01, 2., 3.2, 8., 16.] {
            bank.set(step);
            for phase in [0., 0.125, 0.54321, 1.] {
                let stereo = bank.sample(phase, |offset| [frame(offset); 2]);
                let mono = bank.sample_mono(phase, frame);
                assert_eq!(stereo.map(f32::to_bits), [mono.to_bits(); 2]);
            }
        }
    }
}
