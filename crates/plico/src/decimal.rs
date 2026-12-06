//! Exact decimal arithmetic adapted from MyGO's ui/decimal.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20. See third_party/mygo-LICENSE.

use num_bigint::{BigInt, Sign};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    Invalid,
    Precision,
    Below,
    Above,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    pub(crate) min: Option<BigInt>,
    pub(crate) max: Option<BigInt>,
    step: BigInt,
    pub(crate) scale: usize,
}

impl Limits {
    pub(crate) fn parse(min: &str, max: &str, step: &str) -> Self {
        Self::try_parse(min, max, step).expect("invalid decimal input limits or step")
    }

    fn try_parse(min: &str, max: &str, step: &str) -> Option<Self> {
        let scale = step
            .trim()
            .split_once('.')
            .map_or(0, |(_, frac)| frac.len());
        let step = parse_decimal(step, scale)
            .ok()
            .filter(|step| step.sign() == Sign::Plus)?;
        let bound = |bound: &str| {
            (!bound.is_empty())
                .then(|| parse_decimal(bound, scale))
                .transpose()
        };
        let (min, max) = (bound(min).ok()?, bound(max).ok()?);
        if matches!((&min, &max), (Some(min), Some(max)) if min > max) {
            return None;
        }
        Some(Self {
            min,
            max,
            step,
            scale,
        })
    }

    pub(crate) fn validation_message(
        &self,
        fault: Fault,
        localizer: Option<&dyn crate::Localizer>,
    ) -> Cow<'static, str> {
        use crate::DecimalValidation::{
            AtLeast, AtMost, DecimalPlaces, InvalidNumber, WholeNumber,
        };
        let translate = |message: crate::DecimalValidation<'_>| {
            localizer.map_or_else(
                || message.english(),
                |localizer| Cow::Owned(localizer.decimal_validation(message).into_owned()),
            )
        };
        match fault {
            Fault::Invalid => translate(InvalidNumber),
            Fault::Precision if self.scale == 0 => translate(WholeNumber),
            Fault::Precision => translate(DecimalPlaces(self.scale)),
            Fault::Below => translate(AtLeast(&format_decimal(
                self.min.as_ref().unwrap(),
                self.scale,
            ))),
            Fault::Above => translate(AtMost(&format_decimal(
                self.max.as_ref().unwrap(),
                self.scale,
            ))),
        }
    }

    pub(crate) fn range(&self, number: &BigInt) -> Result<(), Fault> {
        if self.min.as_ref().is_some_and(|min| number < min) {
            Err(Fault::Below)
        } else if self.max.as_ref().is_some_and(|max| number > max) {
            Err(Fault::Above)
        } else {
            Ok(())
        }
    }

    pub(crate) fn semantic_range(&self, value: Option<&BigInt>) -> crate::NumericTextRange {
        let approximate = |number: &BigInt| {
            format_decimal(number, self.scale)
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
        };
        // MyGO exposes zero clamped to the configured bounds until the app
        // supplies a parseable value. The text continues to reflect its draft.
        let zero = BigInt::default();
        let now = value.unwrap_or_else(|| {
            self.min
                .as_ref()
                .filter(|min| **min > zero)
                .or_else(|| self.max.as_ref().filter(|max| **max < zero))
                .unwrap_or(&zero)
        });
        crate::NumericTextRange {
            min: self.min.as_ref().and_then(approximate),
            max: self.max.as_ref().and_then(approximate),
            value: approximate(now),
            step: approximate(&self.step),
        }
    }

    pub(crate) fn stepped(&self, value: Option<&BigInt>, direction: i32) -> BigInt {
        let mut number = &self.step * direction;
        if let Some(value) = value {
            number += value;
        }
        if let Some(min) = self.min.as_ref().filter(|min| number < **min) {
            number.clone_from(min);
        }
        if let Some(max) = self.max.as_ref().filter(|max| number > **max) {
            number.clone_from(max);
        }
        number
    }
}

pub(crate) fn parse_decimal(text: &str, scale: usize) -> Result<BigInt, Fault> {
    let text = text.trim();
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if whole.is_empty() && fraction.is_empty() {
        return Err(Fault::Invalid);
    }
    if whole.contains(',')
        && whole.split(',').enumerate().any(|(index, group)| {
            group.is_empty() || group.len() > 3 || index > 0 && group.len() != 3
        })
    {
        return Err(Fault::Invalid);
    }
    let whole_digits = whole.bytes().filter(|digit| *digit != b',');
    if !whole_digits
        .clone()
        .chain(fraction.bytes())
        .all(|digit| digit.is_ascii_digit())
    {
        return Err(Fault::Invalid);
    }
    let (fraction, excess) = fraction.split_at(fraction.len().min(scale));
    if excess.bytes().any(|digit| digit != b'0') {
        return Err(Fault::Precision);
    }
    let digits = std::iter::once(b'0')
        .chain(whole_digits)
        .chain(fraction.bytes())
        .chain(std::iter::repeat_n(b'0', scale - fraction.len()))
        .collect::<Vec<_>>();
    let number = BigInt::parse_bytes(&digits, 10).ok_or(Fault::Invalid)?;
    Ok(if text.starts_with('-') {
        -number
    } else {
        number
    })
}

pub(crate) fn format_decimal(number: &BigInt, scale: usize) -> String {
    let mut digits = number.magnitude().to_str_radix(10);
    if scale > 0 {
        if digits.len() <= scale {
            digits = format!("{:0>width$}", digits, width = scale + 1);
        }
        digits.insert(digits.len() - scale, '.');
    }
    if number.sign() == Sign::Minus {
        digits.insert(0, '-');
    }
    digits
}

/// Controlled, exact-decimal editing state. The application value is a string,
/// while comparisons and increments use integer units of the configured step's scale.
pub struct DecimalDraft {
    limits: Limits,
    source: String,
    number: Option<BigInt>,
    fault: Option<Fault>,
    text: String,
}

impl DecimalDraft {
    /// Start a draft. An empty bound leaves that endpoint open.
    /// Invalid limits or a nonpositive step yield no draft.
    pub fn new(value: &str, min: &str, max: &str, step: &str) -> Option<Self> {
        let mut draft = Self {
            limits: Limits::try_parse(min, max, step)?,
            source: String::new(),
            number: None,
            fault: None,
            text: String::new(),
        };
        draft.reset(value);
        Some(draft)
    }

    /// Reset the draft only when the application has supplied a new value.
    pub fn sync(&mut self, value: &str) {
        if self.source != value {
            self.reset(value);
        }
    }

    pub fn text_mut(&mut self) -> &mut String {
        &mut self.text
    }

    pub fn error(&self, localizer: Option<&dyn crate::Localizer>) -> Cow<'static, str> {
        self.fault
            .map(|fault| self.limits.validation_message(fault, localizer))
            .unwrap_or_default()
    }

    pub fn semantics(&self) -> crate::NumericTextRange {
        self.limits.semantic_range(self.number.as_ref())
    }

    pub fn endpoints_reached(&self) -> [bool; 2] {
        let current = self.number.as_ref();
        [
            current
                .zip(self.limits.min.as_ref())
                .is_some_and(|(value, min)| value <= min),
            current
                .zip(self.limits.max.as_ref())
                .is_some_and(|(value, max)| value >= max),
        ]
    }

    /// Apply a new text edit and report whether its exact numeric value changed.
    /// The invalid or incomplete draft remains editable.
    pub fn edit(&mut self, value: &mut String) -> bool {
        if self.text.trim().is_empty() {
            self.fault = None;
            return false;
        }
        match parse_decimal(&self.text, self.limits.scale)
            .and_then(|number| self.limits.range(&number).map(|()| number))
        {
            Ok(number) => {
                self.fault = None;
                self.apply(value, number)
            }
            Err(fault) => {
                self.fault = Some(fault);
                false
            }
        }
    }

    pub fn step(&mut self, value: &mut String, direction: i32) -> bool {
        let number = self.limits.stepped(self.number.as_ref(), direction);
        let changed = self.apply(value, number);
        self.fault = None;
        self.text.clone_from(value);
        changed
    }

    /// Restore the canonical display on blur if the draft is valid.
    pub fn finish(&mut self) -> bool {
        if self.fault.is_some() {
            return false;
        }
        let display = self.number.as_ref().map_or_else(
            || self.source.clone(),
            |number| format_decimal(number, self.limits.scale),
        );
        let changed = display != self.text;
        self.text = display;
        changed
    }

    fn reset(&mut self, value: &str) {
        self.source.clear();
        self.source.push_str(value);
        self.number = None;
        self.fault = None;
        self.text.clear();
        self.text.push_str(value);
        if !value.trim().is_empty() {
            match parse_decimal(value, self.limits.scale) {
                Ok(number) => {
                    self.fault = self.limits.range(&number).err();
                    self.text = format_decimal(&number, self.limits.scale);
                    self.number = Some(number);
                }
                Err(fault) => self.fault = Some(fault),
            }
        }
    }

    fn apply(&mut self, value: &mut String, number: BigInt) -> bool {
        let changed = self.number.as_ref() != Some(&number);
        *value = format_decimal(&number, self.limits.scale);
        self.source.clone_from(value);
        self.number = Some(number);
        changed
    }
}
