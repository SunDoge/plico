//! CSS timing curves, following MyGO ui/motion.go at 2b2ff53d (MIT).

/// A cubic timing curve with endpoints (0, 0) and (1, 1).
/// Horizontal control coordinates are in 0..=1; vertical ones may overshoot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier([f32; 4]);

// The private constructor invariant excludes NaN.
impl Eq for CubicBezier {}

impl TryFrom<[f32; 4]> for CubicBezier {
    type Error = &'static str;

    fn try_from(points: [f32; 4]) -> Result<Self, Self::Error> {
        let [x1, _, x2, _] = points;
        if points.iter().all(|v| v.is_finite())
            && (0. ..=1.).contains(&x1)
            && (0. ..=1.).contains(&x2)
        {
            Ok(Self(points))
        } else {
            Err("cubic bezier needs finite coordinates and x controls in 0..=1")
        }
    }
}

fn axis(t: f64, a: f64, b: f64) -> f64 {
    let u = 1. - t;
    3. * u * u * t * a + 3. * u * t * t * b + t * t * t
}
fn derivative(t: f64, a: f64, b: f64) -> f64 {
    let u = 1. - t;
    3. * (u * u * a + 2. * u * t * (b - a) + t * t * (1. - b))
}

impl CubicBezier {
    fn parameter(self, x: f64) -> f64 {
        let [a, _, b, _] = self.0.map(f64::from);
        let mut t = x;
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..48 {
            let error = axis(t, a, b) - x;
            if error == 0. {
                break;
            }
            if error < 0. {
                lo = t;
            } else {
                hi = t;
            }
            let next = t - error / derivative(t, a, b);
            if (hi - lo) < 1e-13 || (next - t).abs() < 1e-14 {
                break;
            }
            t = if next > lo && next < hi {
                next
            } else {
                (lo + hi) / 2.
            };
        }
        t
    }

    pub(super) fn sample(self, x: f64) -> f64 {
        if x == 0. || x == 1. {
            return x;
        }
        let [_, a, _, b] = self.0.map(f64::from);
        axis(self.parameter(x), a, b)
    }

    pub(super) fn slope(self, x: f64) -> f64 {
        let [x1, y1, x2, y2] = self.0.map(f64::from);
        let t = self.parameter(x);
        let dx = derivative(t, x1, x2);
        if dx > 1e-12 {
            return derivative(t, y1, y2) / dx;
        }
        // A vertical tangent has no finite instantaneous velocity to hand to a spring.
        let lo = (x - 1e-6).max(0.);
        let hi = (x + 1e-6).min(1.);
        (self.sample(hi) - self.sample(lo)) / (hi - lo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inverts_time_and_preserves_tangents_and_overshoot() {
        let curve = CubicBezier::try_from([1., 1.5, 0., 1.5]).unwrap();
        assert_eq!(curve.sample(0.), 0.);
        assert_eq!(curve.sample(1.), 1.);
        assert_eq!(curve.sample(0.5), 1.25);
        assert!(curve.slope(0.5).is_finite());
        let curve = CubicBezier::try_from([0., 0., 0., 1.]).unwrap();
        assert!((curve.sample(0.125) - 0.5).abs() < 1e-10);
        assert!((curve.slope(0.125) - 2.).abs() < 1e-10);
        for invalid in [
            [-0.1, 0., 1., 1.],
            [0., f32::NAN, 1., 1.],
            [0., 0., 1.1, 1.],
        ] {
            assert!(CubicBezier::try_from(invalid).is_err());
        }
    }
}
