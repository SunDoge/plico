//! Bounded number input following MyGO's `ui/number.go`.

use std::{borrow::Cow, ops::RangeInclusive};

use plico::NumberFormat;

use super::{field_frame::stepped_input, text_input};
use crate::Ui;

struct Draft {
    text: String,
    value: f64,
    format: NumberFormat,
    focused: bool,
}

/// Editable number field with keyboard and button steppers.
#[must_use = "call .show(ui) to declare the number field"]
pub struct NumberInput<'a> {
    label: Cow<'a, str>,
    value: &'a mut f64,
    range: RangeInclusive<f64>,
    step: f64,
}

impl NumberInput<'_> {
    /// Declare the field and report whether the application value changed.
    /// Invalid drafts stay visible until submission or loss of focus.
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let Some(format) = NumberFormat::new(*self.range.start(), *self.range.end(), self.step)
        else {
            return false;
        };
        let value = self.value;
        let before = *value;
        *value = format.clamp(*value);
        let initial = *value;
        ui.local(
            || Draft {
                text: format.format(initial),
                value: initial,
                format,
                focused: false,
            },
            |draft, ui| show_field(ui, draft, &self.label, value, format),
        );
        before != *value
    }
}

fn show_field(
    ui: &mut Ui<'_>,
    draft: &mut Draft,
    label: &str,
    value: &mut f64,
    format: NumberFormat,
) {
    if draft.value != *value || draft.format != format {
        draft.text = format.format(*value);
        draft.format = format;
    }
    let (response, direction) = stepped_input(
        ui,
        label,
        text_input(label, &mut draft.text).numeric(format.semantics(*value)),
        format.endpoints_reached(*value),
    );
    if (response.changed() || response.submitted())
        && let Some(parsed) = format.parse(&draft.text)
    {
        *value = parsed;
    }
    if direction != 0 {
        *value = format.step(*value, direction);
    }
    if direction != 0 || response.submitted() || (draft.focused && !response.focused) {
        let canonical = format.format(*value);
        if draft.text != canonical {
            draft.text = canonical;
            ui.request_rebuild();
        }
    }
    if draft.value != *value {
        ui.request_rebuild();
    }
    draft.focused = response.focused;
    draft.value = *value;
}

/// Declare a floating-point editor. The display precision is inferred from
/// `step`; non-finite bounds suppress the field. A non-positive or non-finite
/// step falls back to one unit.
pub fn number_input<'a>(
    label: impl Into<Cow<'a, str>>,
    value: &'a mut f64,
    range: RangeInclusive<f64>,
    step: f64,
) -> NumberInput<'a> {
    NumberInput {
        label: label.into(),
        value,
        range,
        step,
    }
}
