use crate::{MAX_RESAMPLE_REACH, OUTPUT_RATE, Resampler};
use cpal::{FromSample, SizedSample};

const BLOCK: usize = 128;
// The ring holds both sides of the widest filter plus one block of lookahead.
const RING: usize = 2 * MAX_RESAMPLE_REACH + BLOCK;
type Stereo = [f32; 2];

pub(super) struct Converter {
    rate: u32,
    filter: Resampler,
    ring: Box<[Stereo; RING]>,
    produced: i64,
    cursor: i64,
    remainder: u64,
}

impl Converter {
    pub(super) fn new(rate: u32) -> Self {
        Self {
            rate,
            filter: Resampler::new(f64::from(OUTPUT_RATE) / f64::from(rate))
                .expect("device configuration supplies a positive rate"),
            ring: Box::new([[0.; 2]; RING]),
            produced: 0,
            cursor: 0,
            remainder: 0,
        }
    }

    /// Already mixed 48 kHz frames held for resampling the next device block.
    pub(super) fn queued_frames(&self) -> u64 {
        self.produced.saturating_sub(self.cursor).max(0) as u64
    }

    pub(super) fn fill<T: SizedSample + FromSample<f32>>(
        &mut self,
        out: &mut [T],
        channels: usize,
        mut render: impl FnMut(&mut [Stereo]),
    ) {
        let mut scratch = [[0.; 2]; BLOCK];
        if self.rate == OUTPUT_RATE {
            for block in out.chunks_mut(channels * BLOCK) {
                let count = block.len() / channels;
                render(&mut scratch[..count]);
                for (dst, frame) in block.chunks_exact_mut(channels).zip(&scratch[..count]) {
                    write(dst, *frame);
                }
            }
            return;
        }
        for dst in out.chunks_exact_mut(channels) {
            while self.produced <= self.cursor + self.filter.reach() as i64 {
                let start = (self.produced % RING as i64) as usize;
                let count = BLOCK.min(RING - start);
                render(&mut self.ring[start..start + count]);
                self.produced += count as i64;
            }
            let phase = self.remainder as f64 / f64::from(self.rate);
            let frame = self.filter.sample(phase, |offset| {
                let i = self.cursor + i64::from(offset);
                if i < 0 {
                    [0.; 2]
                } else {
                    self.ring[(i % RING as i64) as usize]
                }
            });
            write(dst, frame);
            self.remainder += u64::from(OUTPUT_RATE);
            self.cursor += (self.remainder / u64::from(self.rate)) as i64;
            self.remainder %= u64::from(self.rate);
        }
    }
}

fn write<T: SizedSample + FromSample<f32>>(dst: &mut [T], [left, right]: Stereo) {
    let pcm = |v: f32| T::from_sample(v.clamp(-1., 1. - f32::EPSILON / 2.));
    match dst {
        [mono] => *mono = pcm((left + right) * 0.5),
        [l, r, rest @ ..] => {
            *l = pcm(left);
            *r = pcm(right);
            rest.fill(T::EQUILIBRIUM);
        }
        [] => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn native_rate_preserves_stereo_maps_mono_and_silences_extra_channels() {
        let mut c = Converter::new(48_000);
        let mut dst = [0_u16; 4];
        c.fill(&mut dst, 4, |frames| frames.fill([-0.5, 0.25]));
        assert_eq!(dst, [16384, 40960, 32768, 32768]);
        let mut dst = [0_f32; 257];
        let mut consumed = 0;
        c.fill(&mut dst, 1, |frames| {
            consumed += frames.len();
            frames.fill([-0.5, 0.25]);
        });
        assert_eq!(consumed, dst.len());
        assert_eq!(dst, [-0.125; 257]);
    }

    fn tone(rate: u32, block_size: usize) -> Vec<f32> {
        let mut c = Converter::new(rate);
        let mut dst = vec![0.; rate as usize / 4 * 2];
        let mut i = 0;
        for block in dst.chunks_mut(block_size * 2) {
            c.fill(block, 2, |frames| {
                for pair in frames {
                    let value = 0.5 * (i as f32 * TAU * 440. / OUTPUT_RATE as f32).sin();
                    *pair = [value, -value];
                    i += 1;
                }
            });
        }
        dst
    }

    #[test]
    fn sample_rate_conversion_preserves_pitch_and_phase_across_callbacks() {
        for rate in [44_100, 96_000] {
            let dst = tone(rate, 37);
            assert_eq!(dst, tone(rate, 1024));
            for (i, frame) in dst.as_chunks::<2>().0.iter().enumerate().skip(50) {
                let expected = 0.5 * (i as f32 * TAU * 440. / rate as f32).sin();
                assert!((frame[0] - expected).abs() < 0.001);
                assert_eq!(frame[1], -frame[0]);
            }
        }
    }
}
