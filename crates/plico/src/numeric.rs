//! Controlled scalar input shared by sliders and future numeric editors.

/// Optional numeric metadata for an editor whose actual value is a string.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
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

#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
    /// Snap a value to the step grid and clamp it into the range.
    pub fn normalized(self, value: f64) -> f64 {
        self.normalize(value)
    }
    pub fn increment(self) -> f64 {
        if self.step > 0. {
            self.step
        } else {
            (self.max - self.min) / 100.
        }
    }

    /// Normalize a discrete stepper to its grid, including at an off-grid maximum.
    pub fn normalize_stepper(self, value: f64) -> f64 {
        self.snap_to_grid(value)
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

/// Keep queued step actions ordered so each can clamp independently.
pub(crate) fn editor_steps(
    buffer: &crate::TextBuffer,
    response: crate::InputResponse,
) -> impl Iterator<Item = i32> + '_ {
    response
        .navigation()
        .into_iter()
        .chain(std::iter::from_fn(|| buffer.take_navigation()))
        .filter_map(|navigation| match navigation {
            crate::InputNavigation::Previous => Some(1),
            crate::InputNavigation::Next => Some(-1),
            _ => None,
        })
}
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct SliderResponse {
    changed: bool,
    value: f64,
    /// The upper thumb value for a range slider.
    high: Option<f64>,
    pressed: bool,
}
impl SliderResponse {
    pub(crate) const fn new(changed: bool, value: f64, high: Option<f64>, pressed: bool) -> Self {
        Self {
            changed,
            value,
            high,
            pressed,
        }
    }
    pub const fn pressed(self) -> bool {
        self.pressed
    }
    pub const fn changed(self) -> bool {
        self.changed
    }
    pub const fn value(self) -> f64 {
        self.value
    }
    pub const fn high(self) -> Option<f64> {
        self.high
    }
}

/// Result from a composed [`crate::UiContext::value_control`].
#[derive(Debug, Clone, PartialEq)]
pub struct ValueControlResponse<R> {
    pub inner: R,
    /// True when this declaration consumed a new numeric input value.
    input: bool,
    changed: bool,
    value: f64,
    focused: bool,
}
impl<R> ValueControlResponse<R> {
    pub(crate) const fn new(
        inner: R,
        input: bool,
        changed: bool,
        value: f64,
        focused: bool,
    ) -> Self {
        Self {
            inner,
            input,
            changed,
            value,
            focused,
        }
    }
    pub const fn input(&self) -> bool {
        self.input
    }
    pub const fn changed(&self) -> bool {
        self.changed
    }
    pub const fn value(&self) -> f64 {
        self.value
    }
    pub const fn focused(&self) -> bool {
        self.focused
    }
}
