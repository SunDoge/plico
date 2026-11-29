// Translated from MyGO ui/chart/nonlinear.go. See third_party/README.md.

use super::{Linear, Span, Tick, scale::tick_values};

/// A logarithmic scale for an entirely positive or entirely negative domain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Log {
    pub lo: f64,
    pub hi: f64,
    /// Powers used for ticks and rounding. Zero means ten.
    pub base: f64,
    pub clamp: bool,
}

impl Log {
    pub const fn new(lo: f64, hi: f64) -> Self {
        Self {
            lo,
            hi,
            base: 10.,
            clamp: false,
        }
    }

    fn base(self) -> f64 {
        if self.base == 0. { 10. } else { self.base }
    }

    fn valid(self) -> bool {
        self.lo.is_finite()
            && self.hi.is_finite()
            && self.lo != 0.
            && self.hi != 0.
            && self.lo.is_sign_negative() == self.hi.is_sign_negative()
            && self.base().is_finite()
            && self.base() > 1.
    }

    pub fn at(self, value: f64) -> f32 {
        if !self.valid() || value.is_nan() {
            return f32::NAN;
        }
        let value = if self.clamp {
            bound(value, self.lo, self.hi)
        } else {
            value
        };
        if value != 0. && value.is_sign_negative() != self.lo.is_sign_negative() {
            return f32::NAN;
        }
        if self.lo == self.hi {
            return 0.5;
        }
        (log_ratio(value.abs(), self.lo.abs()) / log_ratio(self.hi.abs(), self.lo.abs())) as f32
    }

    pub fn invert(self, fraction: f32) -> f64 {
        if !self.valid() || fraction.is_nan() {
            return f64::NAN;
        }
        let f = f64::from(if self.clamp {
            fraction.clamp(0., 1.)
        } else {
            fraction
        });
        if f == 0. || self.lo == self.hi {
            return self.lo;
        }
        if f == 1. {
            return self.hi;
        }
        let lo = self.lo.abs();
        let ratio = log_ratio(self.hi.abs(), lo);
        let value = if ratio.abs() < 0.5 {
            lo + lo * (f * ratio).exp_m1()
        } else {
            (positive_log(lo) + f * ratio).exp()
        };
        value.copysign(self.lo)
    }

    pub fn span(self, lo: f64, hi: f64) -> Span {
        Span {
            lo: self.at(lo),
            hi: self.at(hi),
        }
    }

    pub fn nice(self) -> Self {
        if !self.valid() {
            return self;
        }
        let (mut lo, mut hi) = (
            self.lo.abs().min(self.hi.abs()),
            self.lo.abs().max(self.hi.abs()),
        );
        let base = self.base();
        let low = power(log_base(lo, base).floor(), base);
        let high = power(log_base(hi, base).ceil(), base);
        if low > 0. && low <= lo {
            lo = low;
        }
        if high.is_finite() && high >= hi {
            hi = high;
        }
        if self.lo.abs() > self.hi.abs() {
            (lo, hi) = (hi, lo);
        }
        Self {
            lo: lo.copysign(self.lo),
            hi: hi.copysign(self.hi),
            ..self
        }
    }

    pub fn ticks(self, count: usize) -> Vec<Tick> {
        let values = self.values(count);
        let base = self.base();
        let threshold = (base * count as f64 / values.len() as f64).max(1.);
        let singleton = values.len() == 1;
        values
            .into_iter()
            .map(|value| {
                let coefficient =
                    value.abs() / power((log_base(value.abs(), base) + 1e-12).floor(), base);
                let label = if singleton || coefficient <= threshold + 1e-10 {
                    significant_label(value)
                } else {
                    String::new()
                };
                Tick {
                    at: self.at(value),
                    value,
                    label,
                }
            })
            .collect()
    }

    /// Apply a label to every tick, including the normally unlabelled minor ticks.
    pub fn ticks_with(self, count: usize, mut label: impl FnMut(f64) -> String) -> Vec<Tick> {
        self.values(count)
            .into_iter()
            .map(|value| Tick {
                at: self.at(value),
                value,
                label: label(value),
            })
            .collect()
    }

    fn values(self, count: usize) -> Vec<f64> {
        if !self.valid() || count == 0 {
            return Vec::new();
        }
        if self.lo == self.hi {
            return vec![self.lo];
        }
        let (lo, hi) = (
            self.lo.abs().min(self.hi.abs()),
            self.lo.abs().max(self.hi.abs()),
        );
        let base = self.base();
        let (a, b) = (log_base(lo, base), log_base(hi, base));
        let count = count.min(10_000) as f64;
        let mut values = Vec::new();
        if base == base.trunc() && b - a < count && base * (b - a + 2.).ceil() <= 10_000. {
            let first = a.floor();
            let periods = (b.ceil() - first) as usize;
            for i in 0..=periods {
                let exponent = first + i as f64;
                let p = power(exponent, base);
                let divisor = power(-exponent, base);
                for coefficient in 1..base as usize {
                    let coefficient = coefficient as f64;
                    let value = if exponent < 0. && divisor.is_finite() {
                        coefficient / divisor
                    } else {
                        coefficient * p
                    };
                    if value > 0. && (lo..=hi).contains(&value) {
                        values.push(value);
                    }
                }
            }
            if (values.len() as f64) * 2. < count {
                values = tick_values(lo, hi, count);
            }
        } else {
            values = tick_values(a, b, count.min(b - a))
                .into_iter()
                .map(|e| power(e, base))
                .filter(|value| *value > 0. && value.is_finite())
                .collect();
        }
        if self.lo < 0. {
            for value in &mut values {
                *value = -*value;
            }
            values.reverse();
        }
        if self.hi < self.lo {
            values.reverse();
        }
        values
    }
}

/// A symmetric log scale that also represents zero and mixed-sign domains.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SymLog {
    pub lo: f64,
    pub hi: f64,
    /// Size of the approximately linear region. Zero means one.
    pub constant: f64,
    pub clamp: bool,
}

impl SymLog {
    pub const fn new(lo: f64, hi: f64) -> Self {
        Self {
            lo,
            hi,
            constant: 1.,
            clamp: false,
        }
    }

    fn constant(self) -> f64 {
        if self.constant == 0. {
            1.
        } else {
            self.constant
        }
    }

    fn valid(self) -> bool {
        self.lo.is_finite()
            && self.hi.is_finite()
            && self.constant().is_finite()
            && self.constant() > 0.
    }

    pub fn at(self, value: f64) -> f32 {
        if !self.valid() || value.is_nan() {
            return f32::NAN;
        }
        let value = if self.clamp {
            bound(value, self.lo, self.hi)
        } else {
            value
        };
        let c = self.constant();
        let (lo, hi) = (symmetric_log(self.lo, c), symmetric_log(self.hi, c));
        if lo == hi {
            return Linear::new(self.lo, self.hi).at(value);
        }
        ((symmetric_log(value, c) - lo) / (hi - lo)) as f32
    }

    pub fn invert(self, fraction: f32) -> f64 {
        if !self.valid() || fraction.is_nan() {
            return f64::NAN;
        }
        let fraction = if self.clamp {
            fraction.clamp(0., 1.)
        } else {
            fraction
        };
        if fraction == 0. || self.lo == self.hi {
            return self.lo;
        }
        if fraction == 1. {
            return self.hi;
        }
        let c = self.constant();
        let (lo, hi) = (symmetric_log(self.lo, c), symmetric_log(self.hi, c));
        if lo == hi {
            return Linear::new(self.lo, self.hi).invert(fraction);
        }
        let value = lo + f64::from(fraction) * (hi - lo);
        let magnitude = value.abs();
        let expanded = if magnitude > 700. {
            (positive_log(c) + magnitude).exp()
        } else {
            c * magnitude.exp_m1()
        };
        expanded.copysign(value)
    }

    pub fn span(self, lo: f64, hi: f64) -> Span {
        Span {
            lo: self.at(lo),
            hi: self.at(hi),
        }
    }

    pub fn nice(self, count: usize) -> Self {
        if !self.valid() || count == 0 {
            return self;
        }
        let domain = Linear::new(self.lo, self.hi).nice(count);
        if domain.nice(count) != domain {
            return self;
        }
        Self {
            lo: domain.lo,
            hi: domain.hi,
            ..self
        }
    }

    pub fn ticks(self, count: usize) -> Vec<Tick> {
        if !self.valid() {
            return Vec::new();
        }
        self.project(Linear::new(self.lo, self.hi).ticks(count))
    }

    pub fn ticks_with(self, count: usize, label: impl FnMut(f64) -> String) -> Vec<Tick> {
        if !self.valid() {
            return Vec::new();
        }
        self.project(Linear::new(self.lo, self.hi).ticks_with(count, label))
    }

    fn project(self, mut ticks: Vec<Tick>) -> Vec<Tick> {
        for tick in &mut ticks {
            tick.at = self.at(tick.value);
        }
        ticks
    }
}

fn bound(value: f64, lo: f64, hi: f64) -> f64 {
    value.clamp(lo.min(hi), lo.max(hi))
}

// Normalize subnormals before taking the logarithm, as in MyGO.
fn positive_log(value: f64) -> f64 {
    if value > 0. && value < f64::MIN_POSITIVE {
        (value * (1_u64 << 52) as f64).ln() - 52. * std::f64::consts::LN_2
    } else {
        value.ln()
    }
}

fn log_ratio(value: f64, lo: f64) -> f64 {
    let relative = (value - lo) / lo;
    if relative.abs() < 0.5 {
        relative.ln_1p()
    } else {
        positive_log(value) - positive_log(lo)
    }
}

fn log_base(value: f64, base: f64) -> f64 {
    if value >= f64::MIN_POSITIVE && base == 10. {
        value.log10()
    } else if value >= f64::MIN_POSITIVE && base == 2. {
        value.log2()
    } else {
        positive_log(value) / base.ln()
    }
}

fn power(exponent: f64, base: f64) -> f64 {
    if base == 2. {
        exponent.exp2()
    } else if base == std::f64::consts::E {
        exponent.exp()
    } else {
        base.powf(exponent)
    }
}

fn symmetric_log(value: f64, constant: f64) -> f64 {
    let ratio = value.abs() / constant;
    let logarithm = if ratio.is_infinite() {
        positive_log(value.abs()) - positive_log(constant)
    } else {
        ratio.ln_1p()
    };
    logarithm.copysign(value)
}

fn significant_label(value: f64) -> String {
    // Render six significant digits, switching at the same exponents as Go's 'g' format.
    let scientific = format!("{value:.5e}");
    let (digits, exponent) = scientific.split_once('e').unwrap();
    let exponent: i32 = exponent.parse().unwrap();
    if (-4..6).contains(&exponent) {
        let fixed = format!("{value:.precision$}", precision = (5 - exponent) as usize);
        if fixed.contains('.') {
            fixed.trim_end_matches('0').trim_end_matches('.').into()
        } else {
            fixed
        }
    } else {
        format!(
            "{}e{exponent:+03}",
            digits.trim_end_matches('0').trim_end_matches('.')
        )
    }
}
