// Translated from MyGO ui/chart/scale.go. See third_party/README.md.

/// An interval along a plot axis, in fractions of the plotting area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub lo: f32,
    pub hi: f32,
}

impl Span {
    /// Endpoints in plot order, including descending axes.
    pub const fn new(lo: f32, hi: f32) -> Self {
        Self { lo, hi }
    }

    pub const fn midpoint(self) -> f32 {
        (self.lo + self.hi) * 0.5
    }
}

/// A tick position, its data value, and its label.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub at: f32,
    pub value: f64,
    pub label: String,
}

impl Tick {
    pub(super) fn project(
        values: Vec<f64>,
        at: impl Fn(f64) -> f32,
        mut label: impl FnMut(f64) -> String,
    ) -> Vec<Self> {
        values
            .into_iter()
            .map(|value| Self {
                at: at(value),
                value,
                label: label(value),
            })
            .collect()
    }
}

/// A linear numeric scale. Descending domains place the larger value first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Linear {
    pub lo: f64,
    pub hi: f64,
    pub clamp: bool,
}

impl Linear {
    pub const fn new(lo: f64, hi: f64) -> Self {
        Self {
            lo,
            hi,
            clamp: false,
        }
    }

    pub fn at(self, value: f64) -> f32 {
        if self.lo == self.hi {
            return 0.5;
        }
        let span = self.hi - self.lo;
        let fraction = if span.is_infinite() && self.lo.is_finite() && self.hi.is_finite() {
            (value * 0.5 - self.lo * 0.5) / (self.hi * 0.5 - self.lo * 0.5)
        } else {
            (value - self.lo) / span
        };
        if self.clamp {
            fraction.clamp(0., 1.) as f32
        } else {
            fraction as f32
        }
    }

    pub fn invert(self, fraction: f32) -> f64 {
        let f = f64::from(if self.clamp {
            fraction.clamp(0., 1.)
        } else {
            fraction
        });
        let span = self.hi - self.lo;
        if span.is_infinite() {
            (1. - f) * self.lo + f * self.hi
        } else {
            self.lo + f * span
        }
    }

    pub fn span(self, lo: f64, hi: f64) -> Span {
        Span::new(self.at(lo), self.at(hi))
    }

    /// Extend the domain to powers of ten multiplied by 1, 2, or 5.
    pub fn nice(self, count: usize) -> Self {
        if count == 0 || !self.lo.is_finite() || !self.hi.is_finite() || self.lo == self.hi {
            return self;
        }
        let mut lo = self.lo.min(self.hi);
        let mut hi = self.lo.max(self.hi);
        let mut previous = 0.;
        for _ in 0..10 {
            let Some((_, _, step)) = spec(lo, hi, count.min(MAX_TICKS) as f64) else {
                break;
            };
            if step == previous {
                break;
            }
            let (a, b) = if step < 0. {
                ((lo * step).ceil() / step, (hi * step).floor() / step)
            } else {
                ((lo / step).floor() * step, (hi / step).ceil() * step)
            };
            if !a.is_finite() || !b.is_finite() {
                break;
            }
            (lo, hi, previous) = (a, b, step);
        }
        if self.hi < self.lo {
            (lo, hi) = (hi, lo);
        }
        Self { lo, hi, ..self }
    }

    pub fn ticks(self, count: usize) -> Vec<Tick> {
        let step = tick_step(self.lo, self.hi, count.min(MAX_TICKS) as f64);
        let decimals = if step > 0. && step < 1. {
            let exponent = -(step.log10() + 1e-9).floor() as i32;
            let scaled = step * 10_f64.powi(exponent);
            exponent as usize + usize::from((scaled - scaled.round()).abs() > 1e-9)
        } else {
            0
        };
        self.ticks_with(count, |value| {
            let value = if value == 0. { 0. } else { value };
            format!("{value:.decimals$}")
        })
    }

    pub fn ticks_with(self, count: usize, label: impl FnMut(f64) -> String) -> Vec<Tick> {
        Tick::project(
            tick_values(self.lo, self.hi, count as f64),
            |value| self.at(value),
            label,
        )
    }
}

/// Return the bounds of the numeric values, ignoring NaNs. Empty input uses 0 to 1.
pub fn extent(values: &[f64]) -> (f64, f64) {
    let (lo, hi) = values
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &value| {
            (lo.min(value), hi.max(value))
        });
    if lo > hi { (0., 1.) } else { (lo, hi) }
}

const MAX_TICKS: usize = 10_000;

fn spec(lo: f64, hi: f64, count: f64) -> Option<(f64, f64, f64)> {
    let rough = (hi - lo) / count;
    if !rough.is_finite() || rough <= 0. {
        return None;
    }
    let power = rough.log10().floor();
    let ratio = rough / 10_f64.powf(power);
    let factor = if ratio >= 50_f64.sqrt() {
        10.
    } else if ratio >= 10_f64.sqrt() {
        5.
    } else if ratio >= 2_f64.sqrt() {
        2.
    } else {
        1.
    };
    let step = if power < 0. {
        -10_f64.powf(-power) / factor
    } else {
        10_f64.powf(power) * factor
    };
    if !step.is_finite() || step == 0. {
        return None;
    }
    let (scale, unscale) = (
        |value| {
            if step < 0. {
                value * -step
            } else {
                value / step
            }
        },
        |value| {
            if step < 0. {
                value / -step
            } else {
                value * step
            }
        },
    );
    let mut a = scale(lo).round();
    let mut b = scale(hi).round();
    if unscale(a) < lo {
        a += 1.;
    }
    if unscale(b) > hi {
        b -= 1.;
    }
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    if b < a && (0.5..2.).contains(&count) {
        spec(lo, hi, count * 2.)
    } else {
        Some((a, b, step))
    }
}

pub(super) fn tick_step(lo: f64, hi: f64, count: f64) -> f64 {
    spec(lo.min(hi), lo.max(hi), count)
        .map_or(0., |(_, _, step)| if step < 0. { -1. / step } else { step })
}

pub(super) fn tick_values(lo: f64, hi: f64, count: f64) -> Vec<f64> {
    if !lo.is_finite() || !hi.is_finite() || count <= 0. {
        return Vec::new();
    }
    if lo == hi {
        return vec![lo];
    }
    let Some((a, b, step)) = spec(lo.min(hi), lo.max(hi), count.min(MAX_TICKS as f64)) else {
        return Vec::new();
    };
    if a > b {
        return Vec::new();
    }
    let mut values: Vec<_> = (0..=((b - a) as usize).min(MAX_TICKS))
        .map(|index| a + index as f64)
        .map(|index| {
            if step < 0. {
                index / -step
            } else {
                index * step
            }
        })
        .collect();
    if lo > hi {
        values.reverse();
    }
    values
}

/// A category scale with spacing expressed as a fraction of each band's step.
#[derive(Clone, Debug)]
pub struct Band<'a> {
    pub labels: &'a [&'a str],
    pub inner: f32,
    pub outer: f32,
    pub align: f32,
}

impl<'a> Band<'a> {
    pub const fn new(labels: &'a [&'a str]) -> Self {
        Self {
            labels,
            inner: 0.,
            outer: 0.,
            align: 0.5,
        }
    }

    pub fn padding(mut self, inner: f32, outer: f32) -> Self {
        self.inner = inner.clamp(0., 1.);
        self.outer = outer.max(0.);
        self
    }

    fn step(&self) -> (f32, f32) {
        let size = self.labels.len() as f32 - self.inner;
        let step = 1. / (size + 2. * self.outer).max(1.);
        (step, (1. - step * size) * self.align)
    }

    pub fn band(&self, index: usize) -> Span {
        let (step, start) = self.step();
        let lo = start + step * index as f32;
        Span::new(lo, lo + step * (1. - self.inner))
    }

    pub fn width(&self) -> f32 {
        self.step().0 * (1. - self.inner)
    }

    pub fn at(&self, index: usize) -> f32 {
        self.band(index).midpoint()
    }

    pub fn index(&self, fraction: f32) -> Option<usize> {
        let (step, start) = self.step();
        let index = (fraction - start + step * self.inner * 0.5) / step;
        (0. ..self.labels.len() as f32)
            .contains(&index)
            .then_some(index as usize)
    }

    pub fn ticks(&self) -> Vec<Tick> {
        self.labels
            .iter()
            .enumerate()
            .map(|(index, &label)| Tick {
                at: self.at(index),
                value: index as f64,
                label: label.into(),
            })
            .collect()
    }
}
