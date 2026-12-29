//! Controlled scalar input shared by sliders and future numeric editors.

/// Optional numeric metadata for an editor whose actual value is a string.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NumericTextRange {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub value: Option<f64>,
    #[serde(default)]
    pub step: Option<f64>,
}

/// Display and input rules for a bounded floating-point text editor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberFormat {
    min: f64,
    max: f64,
    bottom: f64,
    top: f64,
    step: f64,
    decimals: usize,
    scale: f64,
}

impl NumberFormat {
    /// Reversed bounds are accepted. Non-finite bounds cannot be edited.
    pub fn new(min: f64, max: f64, step: f64) -> Option<Self> {
        if !min.is_finite() || !max.is_finite() {
            return None;
        }
        let (min, max) = (min.min(max), min.max(max));
        let step = if step.is_finite() && step > 0. {
            step
        } else {
            1.
        };
        let decimals = decimal_places(step) as usize;
        let scale = 10_f64.powi(decimals as i32);
        let bottom = display_bound(min, scale, true);
        let top = display_bound(max, scale, false);
        let (bottom, top, decimals, scale) = if bottom <= top {
            (bottom, top, decimals, scale)
        } else {
            // Even a range narrower than one display unit must remain editable.
            let decimals = decimals.max(decimal_places(min).max(decimal_places(max)) as usize);
            (min, max, decimals, 10_f64.powi(decimals as i32))
        };
        Some(Self {
            min,
            max,
            bottom,
            top,
            step,
            decimals,
            scale,
        })
    }

    /// Bound an application-provided value without rounding it.
    pub fn clamp(self, value: f64) -> f64 {
        if value.is_finite() {
            value.clamp(self.min, self.max)
        } else {
            self.min
        }
    }

    pub fn format(self, value: f64) -> String {
        let value = value.clamp(self.bottom, self.top);
        let decimals = self.decimals;
        format!("{value:.decimals$}")
    }

    pub fn parse(self, draft: &str) -> Option<f64> {
        draft
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|value| (self.min..=self.max).contains(value))
            .map(|value| self.normalize(value))
    }

    pub fn step(self, value: f64, direction: i32) -> f64 {
        self.normalize(value + f64::from(direction) * self.step)
    }

    pub fn endpoints_reached(self, value: f64) -> [bool; 2] {
        [value <= self.bottom, value >= self.top]
    }

    pub fn semantics(self, value: f64) -> NumericTextRange {
        NumericTextRange {
            min: Some(self.min),
            max: Some(self.max),
            value: Some(value),
            step: Some(self.step),
        }
    }

    fn normalize(self, value: f64) -> f64 {
        let value = value.clamp(self.min, self.max);
        let scaled = value * self.scale;
        let value = if scaled.is_finite() && self.scale.is_finite() {
            scaled.round() / self.scale
        } else {
            value
        };
        value.clamp(self.bottom, self.top)
    }
}

fn display_bound(bound: f64, scale: f64, lower: bool) -> f64 {
    let scaled = bound * scale;
    if !scaled.is_finite() {
        return bound;
    }
    let nearest = scaled.round() / scale;
    if lower && nearest < bound {
        scaled.ceil() / scale
    } else if !lower && nearest > bound {
        scaled.floor() / scale
    } else {
        nearest
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NumericRange {
    pub min: f64,
    pub max: f64,
    pub value: f64,
    /// The upper thumb of a range slider; `None` for a single-value slider.
    pub high: Option<f64>,
    /// Zero means continuous pointer input, arrows use 1/100 of the range.
    pub step: f64,
    pub vertical: bool,
    pub reversed: bool,
}
impl NumericRange {
    /// Build a finite horizontal range. Reversed bounds are sorted. A zero
    /// step gives continuous input. Setting a step leaves external values unsnapped.
    pub fn new(value: f64, bounds: std::ops::RangeInclusive<f64>, step: f64) -> Self {
        let start = if bounds.start().is_finite() {
            *bounds.start()
        } else {
            0.
        };
        let end = if bounds.end().is_finite() && (*bounds.end() - start).is_finite() {
            *bounds.end()
        } else {
            start
        };
        let min = start.min(end);
        let max = start.max(end);
        Self {
            min,
            max,
            value: if value.is_finite() {
                value.clamp(min, max)
            } else {
                min
            },
            step: if step.is_finite() { step.abs() } else { 0. },
            high: None,
            vertical: false,
            reversed: false,
        }
    }

    pub fn valid(self) -> bool {
        [self.min, self.max, self.value, self.step]
            .iter()
            .all(|v| v.is_finite())
            && self.min <= self.max
            && (self.max - self.min).is_finite()
            && self.step >= 0.
            && self.high.is_none_or(|high| {
                high.is_finite() && self.min <= self.value && self.value <= high && high <= self.max
            })
    }
    /// Snap interior values but preserve both slider endpoints.
    pub fn normalize(self, value: f64) -> f64 {
        if !self.valid() {
            return if self.min.is_finite() { self.min } else { 0. };
        }
        if value.is_nan() {
            return self.min;
        }
        let value = value.clamp(self.min, self.max);
        if value == self.min || value == self.max || self.step == 0. {
            return value;
        }
        let steps = (value - self.min) / self.step;
        if !steps.is_finite() {
            return value;
        }
        (self.min + steps.round() * self.step).clamp(self.min, self.max)
    }
    /// Map a track fraction to the unsnapped value. The caller chooses whether
    /// endpoints or the nearest reachable step take priority.
    pub fn value_at_fraction(self, fraction: f64) -> f64 {
        self.min + fraction * (self.max - self.min)
    }
    pub fn fraction(self) -> f64 {
        self.fraction_of(self.value)
    }
    pub fn fraction_of(self, value: f64) -> f64 {
        if self.max == self.min {
            0.
        } else {
            ((value - self.min) / (self.max - self.min)).clamp(0., 1.)
        }
    }
    pub fn increment(self) -> f64 {
        if self.step > 0. {
            self.step
        } else {
            (self.max - self.min) / 100.
        }
    }

    /// Snap to a reachable step, including at the upper endpoint (MyGO ui/widgets.go).
    pub fn snap_to_grid(self, value: f64) -> f64 {
        if self.step == 0. || !self.valid() || value.is_nan() {
            return self.normalize(value);
        }
        let value = value.clamp(self.min, self.max);
        let ticks = (value - self.min) / self.step;
        if !ticks.is_finite() {
            return value;
        }
        if ticks == 0. {
            return self.min;
        }
        let mut snapped = ticks.round().mul_add(self.step, self.min);
        if snapped - self.max > self.step * 1e-9 {
            snapped = (ticks.round() - 1.).mul_add(self.step, self.min);
        }
        if self.min.fract() == 0. && self.step.fract() == 0. {
            return snapped.clamp(self.min, self.max);
        }
        let places = decimal_places(self.min).max(decimal_places(self.step));
        if places < 15 {
            let scale = 10_f64.powi(places as i32);
            let scaled = snapped * scale;
            if scaled.is_finite() {
                snapped = scaled.round() / scale;
            }
        }
        snapped.clamp(self.min, self.max)
    }

    /// Number of visible ticks, including endpoints. Dense grids omit the marks.
    pub fn tick_count(self) -> usize {
        if self.step <= 0. || self.max <= self.min {
            return 0;
        }
        let intervals = ((self.max - self.min) / self.step + 1e-9).floor();
        if (0.0..61.0).contains(&intervals) {
            intervals as usize + 1
        } else {
            0
        }
    }
}

pub(crate) fn decimal_places(value: f64) -> u32 {
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific notation");
    let fraction = mantissa.split_once('.').map_or(0, |(_, tail)| tail.len());
    (fraction as i32 - exponent.parse::<i32>().expect("scientific exponent")).max(0) as u32
}
