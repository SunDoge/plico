use crate::{Decoder, Error, Result, visit_samples};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    pub min: f32,
    pub max: f32,
}

impl Peak {
    fn include(&mut self, sample: f32) {
        let sample = if sample.is_nan() { 0. } else { sample };
        self.min = self.min.min(sample);
        self.max = self.max.max(sample);
    }

    fn clipped(self) -> Self {
        Self {
            min: self.min.max(-1.),
            max: self.max.min(1.),
        }
    }
}

/// Summarize a stream from its current position. Peaks cover the first two
/// channels together and include the final partial group. NaN is silence.
pub fn read_peaks(
    decoder: &mut (impl Decoder + ?Sized),
    frames_per_peak: usize,
) -> Result<(Vec<Peak>, u64)> {
    if frames_per_peak == 0 {
        return Err(Error::Invalid {
            reason: "zero frames per peak",
        });
    }
    let ch = usize::from(decoder.channels());
    let mut peaks = Vec::new();
    let empty = Peak { min: 1., max: -1. };
    let mut current = empty;
    let mut pending = 0;
    let mut total = 0;
    visit_samples(decoder, |mut samples| {
        total += (samples.len() / ch) as u64;
        while !samples.is_empty() {
            let frames = (samples.len() / ch).min(frames_per_peak - pending);
            let (group, rest) = samples.split_at(frames * ch);
            if ch <= 2 {
                for &sample in group {
                    current.include(sample);
                }
            } else {
                for frame in group.chunks_exact(ch) {
                    current.include(frame[0]);
                    current.include(frame[1]);
                }
            }
            samples = rest;
            pending += frames;
            if pending == frames_per_peak {
                peaks.push(current.clipped());
                current = empty;
                pending = 0;
            }
        }
    })?;
    if pending != 0 {
        peaks.push(current.clipped());
    }
    Ok((peaks, total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sound;
    use std::{hint::black_box, time::Instant};

    #[test]
    fn batched_peaks_match_samplewise_clipping_for_partial_multichannel_reads() {
        struct ShortReads<'a> {
            remaining: &'a [f32],
            channels: u16,
        }

        impl Decoder for ShortReads<'_> {
            fn channels(&self) -> u16 {
                self.channels
            }

            fn sample_rate(&self) -> u32 {
                48_000
            }

            fn frame_count(&self) -> Option<u64> {
                None
            }

            fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize> {
                let count = self
                    .remaining
                    .len()
                    .min(dst.len())
                    .min(3 * usize::from(self.channels));
                let (samples, rest) = self.remaining.split_at(count);
                dst[..count].copy_from_slice(samples);
                self.remaining = rest;
                Ok(count)
            }

            fn seek_frame(&mut self, _: u64) -> Result<()> {
                unreachable!("peak reduction is sequential")
            }
        }

        let frames = [
            [1.5, f32::INFINITY, -1.],
            [-0.75, 0.25, 1.],
            [f32::NAN, 0.4, -1.],
            [f32::NEG_INFINITY, -1.5, 1.],
            [0.2, f32::NAN, -1.],
            [-0., 0., 1.],
            [-0.1, 0.8, -1.],
        ];
        for channels in 1..=3 {
            let data: Vec<_> = frames
                .iter()
                .flat_map(|frame| &frame[..channels])
                .copied()
                .collect();
            for group in [1, 2, 4, 8] {
                let expected: Vec<_> = frames
                    .chunks(group)
                    .map(|frames| {
                        let mut peak = Peak { min: 1., max: -1. };
                        for &sample in frames.iter().flat_map(|frame| &frame[..channels.min(2)]) {
                            let sample = if sample.is_nan() {
                                0.
                            } else {
                                sample.clamp(-1., 1.)
                            };
                            peak.min = peak.min.min(sample);
                            peak.max = peak.max.max(sample);
                        }
                        peak
                    })
                    .collect();
                let mut decoder = ShortReads {
                    remaining: &data,
                    channels: channels as u16,
                };
                assert_eq!(
                    read_peaks(&mut decoder, group).unwrap(),
                    (expected, frames.len() as u64)
                );
            }
        }
    }

    #[test]
    #[ignore = "release benchmark"]
    fn profile_waveform_reduction() {
        let frames = 60 * 48_000;
        for channels in [1, 2] {
            let data = (0..frames * usize::from(channels))
                .map(|index| match index % 9973 {
                    0 => f32::NAN,
                    1 => f32::INFINITY,
                    2 => f32::NEG_INFINITY,
                    _ => ((index % 251) as f32 - 125.) / 150.,
                })
                .collect();
            let sound = Sound::new(48_000, channels, data).unwrap();
            for group in [64, 4097] {
                let mut durations = Vec::with_capacity(32);
                for iteration in 0..36 {
                    let start = Instant::now();
                    let result = black_box(read_peaks(&mut sound.decoder(), group).unwrap());
                    let elapsed = start.elapsed();
                    assert_eq!(result.1, frames as u64);
                    assert_eq!(result.0.len(), frames.div_ceil(group));
                    if iteration >= 4 {
                        durations.push(elapsed);
                    }
                }
                durations.sort_unstable();
                eprintln!(
                    "{channels}ch, {group} frames per peak: p50 {:?}, p95 {:?}",
                    durations[16], durations[30]
                );
            }
        }
    }
}
