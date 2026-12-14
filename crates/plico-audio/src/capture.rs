//! MyGO plugins/audiocapture/{dsp,vad,ring}.go @ 492277acc.
//! MIT, see licenses/audiocapture-MIT.txt. Hardware access requires explicit start.
use crate::{Error, Result};
#[cfg(all(
    feature = "capture",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
mod device;
#[cfg(all(
    feature = "capture",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]
pub use device::Microphone;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub peak_db: f32,
    pub rms_db: f32,
    pub clipped: bool,
}

pub fn level(samples: &[f32]) -> Level {
    let mut peak = 0f32;
    let mut energy = 0f64;
    for &s in samples.iter().filter(|x| x.is_finite()) {
        peak = peak.max(s.abs());
        energy += f64::from(s).powi(2);
    }
    let db = |v: f32| (20. * v.log10()).max(-100.);
    Level {
        peak_db: db(peak),
        rms_db: db((energy / samples.len().max(1) as f64).sqrt() as f32),
        clipped: peak >= 1.,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speech {
    Start,
    End,
}

/// Streaming DC rejection and energy-based speech detection. Analyze 10 ms
/// windows independent of callback boundaries. Times count per-channel frames.
pub struct VoiceDetector {
    channels: usize,
    window: usize,
    alpha: f32,
    previous: [(f32, f32); 2],
    frames: u64,
    count: usize,
    energy: f64,
    consecutive: usize,
    speaking: bool,
    threshold_db: f32,
}

impl VoiceDetector {
    pub fn new(sample_rate: u32, channels: u16) -> Result<Self> {
        if sample_rate < 100 || !(1..=2).contains(&channels) {
            return Err(Error::Invalid {
                reason: "expected mono or stereo audio at 100 Hz or higher",
            });
        }
        Ok(Self {
            channels: channels.into(),
            window: (sample_rate / 100) as usize,
            alpha: 1. / (1. + std::f32::consts::TAU * 80. / sample_rate as f32),
            previous: [(0., 0.); 2],
            frames: 0,
            count: 0,
            energy: 0.,
            consecutive: 0,
            speaking: false,
            threshold_db: -40.,
        })
    }

    pub fn set_threshold_db(&mut self, db: f32) {
        if db.is_finite() {
            self.threshold_db = db.clamp(-100., 0.);
        }
    }
    pub fn speaking(&self) -> bool {
        self.speaking
    }

    /// Filter interleaved samples in place. Require 100 ms above threshold
    /// to open, and 400 ms of silence to close.
    pub fn process(
        &mut self,
        samples: &mut [f32],
        mut notify: impl FnMut(u64, Speech),
    ) -> Result<()> {
        if !samples.len().is_multiple_of(self.channels) {
            return Err(Error::Invalid {
                reason: "partial input frame",
            });
        }
        for frame in samples.chunks_exact_mut(self.channels) {
            for (sample, (x, y)) in frame.iter_mut().zip(&mut self.previous) {
                let next = if sample.is_finite() { *sample } else { 0. };
                *y = self.alpha * (*y + next - *x);
                *x = next;
                *sample = *y;
                self.energy += f64::from(*y).powi(2);
            }
            self.frames += 1;
            self.count += 1;
            if self.count < self.window {
                continue;
            }
            let power = self.energy / (self.window * self.channels) as f64;
            self.count = 0;
            self.energy = 0.;
            let above = 10. * power.log10() >= self.threshold_db.into();
            if above == self.speaking {
                self.consecutive = 0;
                continue;
            }
            self.consecutive += 1;
            if self.consecutive >= if above { 10 } else { 40 } {
                self.speaking = above;
                self.consecutive = 0;
                notify(self.frames, if above { Speech::Start } else { Speech::End });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segmentation_is_independent_of_callback_partitioning() {
        let detect = |block| {
            let mut signal: Vec<f32> = (0..1600)
                .map(|i| if i % 2 == 0 { 0.3 } else { -0.3 })
                .collect();
            signal.resize(5600, 0.);
            let mut detector = VoiceDetector::new(8000, 1).unwrap();
            let mut events = vec![];
            for samples in signal.chunks_mut(block) {
                detector
                    .process(samples, |at, event| events.push((at, event)))
                    .unwrap();
            }
            events
        };
        let events = detect(17);
        assert_eq!(events, detect(800));
        assert_eq!(events.len(), 2);
        assert_eq!(events[0], (800, Speech::Start));
        assert_eq!(events[1].1, Speech::End);
        assert_eq!(level(&[f32::NAN]).rms_db, -100.);
        assert!(level(&[1.]).clipped);
    }
}
