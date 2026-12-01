// MyGO audio/mixer.go: a 2×2 gain matrix, interpolated over 5 ms.
const RAMP: u16 = super::OUTPUT_RATE as u16 / 200;

#[derive(Default)]
pub(super) struct Gain {
    current: [f32; 4],
    target: [f32; 4],
    step: [f32; 4],
    remaining: u16,
}
impl Gain {
    pub fn target(&mut self, mono: bool, level: f32, pan: f32, snap: bool) {
        use std::f64::consts::{FRAC_PI_2, SQRT_2};
        let p = f64::from(pan);
        let target = if mono {
            let (sin, cos) = ((p + 1.) * 0.5 * FRAC_PI_2).sin_cos();
            [
                level * (SQRT_2 * cos) as f32,
                0.,
                0.,
                level * (SQRT_2 * sin) as f32,
            ]
        } else if p <= 0. {
            let (sin, cos) = ((p + 1.) * FRAC_PI_2).sin_cos();
            [level, 0., level * cos as f32, level * sin as f32]
        } else {
            let (sin, cos) = (p * FRAC_PI_2).sin_cos();
            [level * cos as f32, level * sin as f32, 0., level]
        };
        if snap {
            self.current = target;
            self.remaining = 0;
        } else if self.target != target {
            self.remaining = RAMP;
            self.step = std::array::from_fn(|i| (target[i] - self.current[i]) / f32::from(RAMP));
        }
        self.target = target;
    }

    pub fn apply(&mut self, [left, right]: [f32; 2], out: &mut [f32; 2], playing: bool) -> bool {
        if self.remaining > 0 {
            self.remaining -= 1;
            for (gain, delta) in self.current.iter_mut().zip(self.step) {
                *gain += delta;
            }
            if self.remaining == 0 {
                self.current = self.target;
            }
        } else if !playing {
            return false;
        }
        let [ll, lr, rl, rr] = self.current;
        out[0] += left * ll + right * rl;
        out[1] += left * lr + right * rr;
        true
    }
}
