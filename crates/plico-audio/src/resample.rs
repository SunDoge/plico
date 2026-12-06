//! Four-point interpolation and band-limited downsampling, following MyGO
//! audio/resample.go and audio/mixer.go at 2b2ff53d (licenses/MyGo-MIT.txt).
mod kernel;
use crate::{Error, Result};
use kernel::Bank;

/// Source frames either side of the current position at the widest filter setting.
pub const MAX_RESAMPLE_REACH: usize = 256;

/// Per-voice filter for fractional source positions. `step` is the number of
/// source frames advanced per output frame. The caller owns the cursor and
/// decides how to supply frames beyond a clip's endpoints or a loop boundary.
pub struct Resampler {
    step: f64,
    bank: Bank,
}

impl Resampler {
    pub fn new(step: f64) -> Result<Self> {
        let mut filter = Self {
            step: 1.,
            bank: Bank::default(),
        };
        filter.set_step(step)?;
        Ok(filter)
    }

    /// Configure outside the per-frame sample loop. Changing rates reuses the
    /// existing weight storage; the first downsampling rate allocates it.
    pub fn set_step(&mut self, step: f64) -> Result<()> {
        if !step.is_finite() || step <= 0. {
            return Err(Error::Invalid {
                reason: "resampling step must be finite and positive",
            });
        }
        if step > 1. {
            self.bank.set(step);
        }
        self.step = step;
        Ok(())
    }

    /// Frames needed from integer offset `1 - reach` through `reach`, inclusive.
    pub fn reach(&self) -> usize {
        if self.step > 1. { self.bank.reach } else { 2 }
    }

    /// Sample at a phase between zero and one. Mono sources can return the
    /// same value in both channels. The callback is never asked for a frame
    /// beyond the reported reach. An invalid phase produces silence.
    pub fn sample(&self, phase: f64, mut frame: impl FnMut(i32) -> [f32; 2]) -> [f32; 2] {
        if !(0. ..=1.).contains(&phase) {
            return [0.; 2];
        }
        if self.step > 1. {
            return self.bank.sample(phase, frame);
        }
        if phase == 0. {
            return frame(0);
        }
        if phase == 1. {
            return frame(1);
        }
        let [a, b, c, d] = [-1, 0, 1, 2].map(frame);
        let t = phase as f32;
        std::array::from_fn(|k| {
            let (a, b, c, d) = (a[k], b[k], c[k], d[k]);
            b + 0.5 * t * (c - a + t * (2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a)))
        })
    }

    pub(crate) fn sample_mono_sinc(&self, phase: f64, frame: impl FnMut(i32) -> f32) -> f32 {
        if (0. ..=1.).contains(&phase) {
            self.bank.sample_mono(phase, frame)
        } else {
            0.
        }
    }
}
