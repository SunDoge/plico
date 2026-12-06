//! A bounded number field ported from MyGO's `ui/number.go`.
use crate::prelude::*;
use crate::{NumberFormat, NumericTextRange, TextBuffer, numeric::editor_steps};
use std::borrow::Cow;

#[derive(Clone)]
struct NumberEntry {
    buffer: TextBuffer,
    last: f64,
    focused: bool,
    format: NumberFormat,
}

impl PartialEq for NumberEntry {
    fn eq(&self, other: &Self) -> bool {
        self.last.to_bits() == other.last.to_bits()
            && self.focused == other.focused
            && self.format == other.format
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
    let Some(format) = NumberFormat::new(min, max, step) else {
        return false;
    };
    let before = *value;
    *value = format.clamp(*value);
    let state = cx.state(|| {
        let buffer = TextBuffer::new();
        buffer.set(format.format(*value).into());
        NumberEntry {
            buffer,
            last: *value,
            focused: false,
            format,
        }
    });
    let mut entry = state.get();
    if entry.last != *value || entry.format != format {
        entry.buffer.set(format.format(*value).into());
        entry.last = *value;
        entry.format = format;
    }
    let revision = entry.buffer.revision();
    let (response, button_direction) = stepped_field(
        cx,
        label,
        &entry.buffer,
        format.semantics(*value),
        format.endpoints_reached(*value),
        Cow::Borrowed(""),
    );

    if (response.changed() || response.submitted())
        && let Some(parsed) = entry.buffer.with_value(|draft| format.parse(draft))
    {
        *value = parsed;
    }
    let mut stepped = false;
    for direction in editor_steps(&entry.buffer, response)
        .chain((button_direction != 0).then_some(button_direction))
    {
        *value = format.step(*value, direction);
        stepped = true;
    }
    if stepped || response.submitted() || entry.focused && !response.focused() {
        let formatted = format.format(*value);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_to_the_steps_precision_and_keeps_display_bounds_inside_the_range() {
        let whole = NumberFormat::new(0., 2.5, 1.).unwrap();
        let tenths = NumberFormat::new(0.29, 3., 0.1).unwrap();
        let hundredths = NumberFormat::new(0.29, 3., 0.05).unwrap();
        assert_eq!(whole.format(2.5), "2");
        assert_eq!(tenths.format(2.5), "2.5");
        assert_eq!(hundredths.format(2.5), "2.50");
        assert_eq!(tenths.format(0.29), "0.3");
        assert_eq!(hundredths.format(0.29), "0.29");
        assert_eq!(whole.step(2., 1), 2.);
        assert_eq!(whole.parse("2.51"), None);
        let narrow = NumberFormat::new(0.31, 0.29, 1.).unwrap();
        assert_eq!(narrow.format(0.29), "0.29");
        assert_eq!(narrow.parse("0.30"), Some(0.30));
    }
}
