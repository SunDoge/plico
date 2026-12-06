//! MyGO DecimalInput port from ui/decimal.go at 74c3f26d8725e839a611e7ce0ef38388a906db20.
//! See third_party/mygo-LICENSE.

use super::numberinput::stepped_field;
use crate::decimal::Fault;
use crate::{
    TextBuffer,
    decimal::{Limits, format_decimal, parse_decimal},
    numeric::editor_steps,
    prelude::*,
};

#[derive(Clone)]
struct Entry {
    buffer: TextBuffer,
    shown: String,
    limits: Limits,
    fault: Option<Fault>,
    focused: bool,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.shown == other.shown
            && self.limits == other.limits
            && self.fault == other.fault
            && self.focused == other.focused
            && self.buffer.revision() == other.buffer.revision()
    }
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DecimalEntry")
            .field("shown", &self.shown)
            .field("limits", &self.limits)
            .field("fault", &self.fault)
            .finish_non_exhaustive()
    }
}

impl Entry {
    fn sync(&mut self, value: &str) {
        self.shown = value.into();
        let (display, fault) = if value.trim().is_empty() {
            (value.into(), None)
        } else {
            match parse_decimal(value, self.limits.scale) {
                Ok(number) => (
                    format_decimal(&number, self.limits.scale),
                    self.limits.range(&number).err(),
                ),
                Err(fault) => (value.into(), Some(fault)),
            }
        };
        self.fault = fault;
        if !self.buffer.with_value(|text| text == display) {
            self.buffer.set(display.into());
        }
    }
}

/// Edits an exact, base-10 decimal without rounding. Give an empty string for
/// either unbounded limit. A valid edit updates the controlled value at once.
/// Invalid text stays in the field with an error until it is corrected.
/// Returns whether the numeric value changed, regardless of display spelling.
#[track_caller]
pub fn decimal_input(
    cx: &mut UiContext<'_>,
    label: &str,
    value: &mut String,
    min: &str,
    max: &str,
    step: &str,
) -> bool {
    let limits = Limits::parse(min, max, step);
    let state = cx.state(|| {
        let mut entry = Entry {
            buffer: TextBuffer::new(),
            shown: String::new(),
            limits: limits.clone(),
            fault: None,
            focused: false,
        };
        entry.sync(value);
        entry
    });
    let mut entry = state.get();
    if entry.shown != *value || entry.limits != limits {
        entry.limits = limits.clone();
        entry.sync(value);
    }
    let before = parse_decimal(value, limits.scale).ok();
    let old_fault = entry.fault;
    let old_revision = entry.buffer.revision();
    let message = old_fault
        .map(|fault| limits.validation_message(fault, Some(cx.localizer())))
        .unwrap_or_default();
    let current = before.as_ref();
    let (response, direction) = stepped_field(
        cx,
        label,
        &entry.buffer,
        limits.semantic_range(current),
        [
            current
                .zip(limits.min.as_ref())
                .is_some_and(|(value, min)| value <= min),
            current
                .zip(limits.max.as_ref())
                .is_some_and(|(value, max)| value >= max),
        ],
        message,
    );
    let mut current = before.clone();
    if response.changed() {
        let parsed = entry.buffer.with_value(|text| {
            if text.trim().is_empty() {
                Ok(None)
            } else {
                let number = parse_decimal(text, limits.scale)?;
                limits.range(&number)?;
                Ok(Some(number))
            }
        });
        match parsed {
            Ok(number) => {
                entry.fault = None;
                if let Some(number) = number {
                    *value = format_decimal(&number, limits.scale);
                    entry.shown.clone_from(value);
                    current = Some(number);
                }
            }
            Err(fault) => entry.fault = Some(fault),
        }
    }
    // Preserve order when a platform delivers several accessibility actions
    // together. Each action clamps independently, including at a bound.
    let mut stepped = direction != 0;
    if stepped {
        current = Some(limits.stepped(current.as_ref(), direction));
    }
    for direction in editor_steps(&entry.buffer, response) {
        current = Some(limits.stepped(current.as_ref(), direction));
        stepped = true;
    }
    if stepped {
        *value = format_decimal(current.as_ref().expect("stepped decimal"), limits.scale);
        entry.sync(value);
    } else if entry.focused && !response.focused() && entry.fault.is_none() {
        entry.sync(value);
    }
    entry.focused = response.focused();
    if old_fault != entry.fault || before != current || old_revision != entry.buffer.revision() {
        cx.request_rebuild();
    }
    state.set(entry);
    before != current
}

#[cfg(test)]
mod tests;
