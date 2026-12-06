//! Editable exact decimal field using the retained text editor.

use std::{borrow::Cow, rc::Rc};

use plico::{DecimalDraft, Localizer};

use crate::{
    Ui,
    widgets::{number_input::stepped_input, text_input},
};

#[derive(Default)]
struct State {
    min: String,
    max: String,
    step: String,
    draft: Option<DecimalDraft>,
    focused: bool,
}

/// Exact base-10 editor with optional lower and upper bounds.
#[must_use = "call .show(ui) to declare the decimal field"]
pub struct DecimalInput<'a> {
    label: Cow<'a, str>,
    value: &'a mut String,
    min: &'a str,
    max: &'a str,
    step: &'a str,
}

impl<'a> DecimalInput<'a> {
    pub fn min(mut self, value: &'a str) -> Self {
        self.min = value;
        self
    }

    pub fn max(mut self, value: &'a str) -> Self {
        self.max = value;
        self
    }

    /// Return true when the exact numeric value changes.
    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        ui.local(State::default, |state, ui| {
            if state.min != self.min || state.max != self.max || state.step != self.step {
                self.min.clone_into(&mut state.min);
                self.max.clone_into(&mut state.max);
                self.step.clone_into(&mut state.step);
                state.draft = DecimalDraft::new(self.value, self.min, self.max, self.step);
                state.focused = false;
            }
            let Some(draft) = &mut state.draft else {
                return false;
            };
            draft.sync(self.value);
            let semantics = draft.semantics();
            let endpoints = draft.endpoints_reached();
            let localizer = ui.env::<Rc<dyn Localizer>>().map(Rc::as_ref);
            let message = draft.error(localizer);
            let (response, direction) = stepped_input(
                ui,
                &self.label,
                text_input(self.label.as_ref(), draft.text_mut())
                    .numeric(semantics)
                    .validation_error(message),
                endpoints,
            );
            let mut changed = response.changed() && draft.edit(self.value);
            if direction != 0 {
                changed |= draft.step(self.value, direction);
            }
            let canonicalized = state.focused && !response.focused && draft.finish();
            state.focused = response.focused;
            if response.changed() || direction != 0 || canonicalized {
                ui.request_rebuild();
            }
            changed
        })
    }
}

/// Declare an exact decimal editor. The precision is the number of decimal
/// places in `step` (e.g. `"0.01"`), and the value remains a string throughout
/// editing. Reversed or invalid bounds and invalid steps suppress the field.
/// A localizer provided as `Rc<dyn plico::Localizer>` supplies validation messages.
pub fn decimal_input<'a>(
    label: impl Into<Cow<'a, str>>,
    value: &'a mut String,
    step: &'a str,
) -> DecimalInput<'a> {
    DecimalInput {
        label: label.into(),
        value,
        min: "",
        max: "",
        step,
    }
}
