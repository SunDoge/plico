//! A bounded number field ported from MyGO's `ui/number.go`.
use crate::prelude::*;
use crate::{
    NumericTextRange, TextBuffer,
    numeric::{decimal_places, editor_steps},
};
use std::borrow::Cow;

#[derive(Clone)]
struct NumberEntry {
    buffer: TextBuffer,
    last: f64,
    focused: bool,
    decimals: usize,
}

impl PartialEq for NumberEntry {
    fn eq(&self, other: &Self) -> bool {
        self.last.to_bits() == other.last.to_bits()
            && self.focused == other.focused
            && self.decimals == other.decimals
            && self.buffer.revision() == other.buffer.revision()
    }
}

impl std::fmt::Debug for NumberEntry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NumberEntry")
            .field("last", &self.last)
            .field("focused", &self.focused)
            .field("revision", &self.buffer.revision())
            .finish()
    }
}

/// A bounded number field (MyGO `NumberInput`): a text field between two
/// bounds with − and + buttons changing it by `step`. Typed text applies as
/// soon as it parses to a number inside the bounds; Up/Down step it, and Enter
/// or leaving the field rewrites it in canonical form. Invalid text restores
/// the current value when submitted or blurred.
/// Returns whether the value changed.
/// Non-finite bounds skip the control without changing the value. Non-finite
/// values reset to the lower bound; reversed finite bounds are accepted.
///
/// Values use the decimal places implied by `step`. A zero step leaves the
/// buttons at one whole unit.
///
/// ```text
/// if number_input(cx, "Copies", &mut copies, 1., 99., 1.) {
///     update(copies);
/// }
/// ```
#[track_caller]
pub fn number_input(
    cx: &mut UiContext,
    label: &str,
    value: &mut f64,
    min: f64,
    max: f64,
    step: f64,
) -> bool {
    if !min.is_finite() || !max.is_finite() {
        return false;
    }
    let before = *value;
    let (min, max) = if min <= max { (min, max) } else { (max, min) };
    let step = if step.is_finite() && step > 0. {
        step
    } else {
        1.
    };
    let decimals = decimal_places(step) as usize;
    let base_scale = 10_f64.powi(decimals as i32);
    let lower = display_bound(min, base_scale, true);
    let upper = display_bound(max, base_scale, false);
    let (bottom, top, decimals) = if lower <= upper {
        (lower, upper, decimals)
    } else {
        // A range narrower than a display unit still needs legible bounds.
        (
            min,
            max,
            decimals.max(decimal_places(min).max(decimal_places(max)) as usize),
        )
    };
    let scale = 10_f64.powi(decimals as i32);
    let display = |value: f64| format_number(value.clamp(bottom, top), decimals);
    *value = if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    };
    let state = cx.state(|| {
        let buffer = TextBuffer::new();
        buffer.set(display(*value).into());
        NumberEntry {
            buffer,
            last: *value,
            focused: false,
            decimals,
        }
    });
    let mut entry = state.get();
    if entry.last != *value || entry.decimals != decimals {
        entry.buffer.set(display(*value).into());
        entry.last = *value;
        entry.decimals = decimals;
    }
    let revision = entry.buffer.revision();
    let (response, button_direction) = stepped_field(
        cx,
        label,
        &entry.buffer,
        NumericTextRange {
            min: Some(min),
            max: Some(max),
            value: Some(*value),
            step: Some(step),
        },
        [*value <= bottom, *value >= top],
        Cow::Borrowed(""),
    );

    let normalize = |number: f64| {
        let number = number.clamp(min, max);
        let scaled = number * scale;
        if scaled.is_finite() && scale.is_finite() {
            (scaled.round() / scale).clamp(bottom, top)
        } else {
            number.clamp(bottom, top)
        }
    };
    if (response.changed() || response.submitted())
        && let Some(parsed) = entry
            .buffer
            .with_value(parse_number)
            .filter(|v| (min..=max).contains(v))
    {
        *value = normalize(parsed);
    }
    let mut stepped = false;
    for direction in editor_steps(&entry.buffer, response)
        .chain((button_direction != 0).then_some(button_direction))
    {
        *value = normalize(*value + f64::from(direction) * step);
        stepped = true;
    }
    if stepped || response.submitted() || entry.focused && !response.focused() {
        let formatted = display(*value);
        if !entry.buffer.with_value(|text| text == formatted) {
            entry.buffer.set(formatted.into());
        }
    }
    entry.last = *value;
    entry.focused = response.focused();
    if *value != before || revision != entry.buffer.revision() {
        cx.request_rebuild();
    }
    state.set(entry);
    *value != before
}

pub(super) fn stepped_field(
    cx: &mut UiContext<'_>,
    label: &str,
    buffer: &TextBuffer,
    range: NumericTextRange,
    [at_min, at_max]: [bool; 2],
    error: Cow<'_, str>,
) -> (crate::InputResponse, i32) {
    let metrics = cx.theme().metrics;
    row(cx)
        .gap(metrics.space(1))
        .shrink(0.)
        .align(Align::Center)
        .children(|cx| {
            let response = text_input(cx, label, buffer)
                .width(metrics.space(20))
                .min_width(0.)
                .shrink(1.)
                .numeric_editor(range)
                .validation_error(error)
                .response();
            let mut direction = 0;
            for (symbol, action, step, disabled) in
                [("−", "Decrease", -1, at_min), ("+", "Increase", 1, at_max)]
            {
                if button(cx)
                    .text(symbol)
                    .aria_label(format!("{action} {label}"))
                    .padding_y(metrics.space(1))
                    .padding_x(metrics.space(2))
                    .disabled(disabled)
                    .clicked()
                {
                    direction = step;
                }
            }
            (response, direction)
        })
        .inner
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

fn parse_number(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

fn format_number(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_to_the_steps_precision_and_keeps_display_bounds_inside_the_range() {
        assert_eq!(format_number(3., 0), "3");
        assert_eq!(format_number(2.5, 1), "2.5");
        assert_eq!(format_number(2.50, 2), "2.50");
        assert_eq!(decimal_places(1.), 0);
        assert_eq!(decimal_places(0.05), 2);
        assert_eq!(decimal_places(0.1), 1);
        assert_eq!(display_bound(0.29, 100., true), 0.29);
        assert_eq!(display_bound(0.29, 100., false), 0.29);
        assert_eq!(display_bound(0.29, 10., true), 0.3);
        assert_eq!(display_bound(2.5, 1., false), 2.);
    }
}
