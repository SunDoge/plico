use crate::{Decoder, Error, Result, visit_samples};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    pub min: f32,
    pub max: f32,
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
    visit_samples(decoder, |samples| {
        for frame in samples.chunks_exact(ch) {
            for &v in &frame[..ch.min(2)] {
                let sample = if v.is_nan() { 0. } else { v.clamp(-1., 1.) };
                current.min = current.min.min(sample);
                current.max = current.max.max(sample);
            }
            pending += 1;
            total += 1;
            if pending == frames_per_peak {
                peaks.push(current);
                current = empty;
                pending = 0;
            }
        }
    })?;
    if pending != 0 {
        peaks.push(current);
    }
    Ok((peaks, total))
}
