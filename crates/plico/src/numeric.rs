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
