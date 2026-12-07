use std::borrow::Cow;

use crate::widgets::{InputNavigation, button_base, icon, row, text_input};
use crate::{Align, Color, Justify, Length, Ui};

use super::{Suggestions, ranked_matches, select_editor_text};

/// Result of one editable suggestion field declaration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SuggestionResponse {
    pub changed: bool,
    pub submitted: bool,
    /// Original index in the supplied option list.
    pub chosen: Option<usize>,
}

/// Editable choice or completion field. Choices commit only an offered value;
/// autocomplete writes both user input and accepted completions.
#[must_use = "call .show(ui) to render"]
pub struct SuggestionField<'a> {
    label: Cow<'a, str>,
    value: &'a mut String,
    options: &'a [&'a str],
    placeholder: Cow<'a, str>,
    width: Option<f32>,
    autofocus: bool,
    request_focus: bool,
    restricted: bool,
}

#[derive(Default)]
struct State {
    draft: String,
    suggestions: Suggestions,
    filtering: bool,
    select_all: bool,
}

pub fn combobox<'a>(
    label: impl Into<Cow<'a, str>>,
    value: &'a mut String,
    options: &'a [&'a str],
) -> SuggestionField<'a> {
    SuggestionField {
        label: label.into(),
        value,
        options,
        placeholder: "".into(),
        width: None,
        autofocus: false,
        request_focus: false,
        restricted: true,
    }
}

pub fn autocomplete<'a>(
    label: impl Into<Cow<'a, str>>,
    value: &'a mut String,
    options: &'a [&'a str],
) -> SuggestionField<'a> {
    let mut field = combobox(label, value, options);
    field.restricted = false;
    field
}

impl<'a> SuggestionField<'a> {
    pub fn placeholder(mut self, placeholder: impl Into<Cow<'a, str>>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn autofocus(mut self, enabled: bool) -> Self {
        self.autofocus = enabled;
        self
    }

    pub fn request_focus(mut self, enabled: bool) -> Self {
        self.request_focus = enabled;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> SuggestionResponse {
        ui.local(State::default, |state, ui| self.declare(ui, state))
    }

    fn declare(self, ui: &mut Ui<'_>, state: &mut State) -> SuggestionResponse {
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let width = self
            .width
            .unwrap_or(spacing * if self.restricted { 36. } else { 32. });
        if !state.filtering || !self.restricted {
            state.draft.clone_from(self.value);
        }
        let rtl = ui.env::<plico::Direction>() == Some(&plico::Direction::Rtl);
        let arrow_width = spacing * 7.;
        let (field, response) = row()
            .width(width)
            .max_width(Length::Percent(100.))
            .align(Align::Center)
            .radius(f32::from(metrics.radius))
            .background(Color::Surface)
            .border(1., Color::Border)
            .show_id(ui, |ui| {
                let editor = text_input(self.label.as_ref(), &mut state.draft)
                    .placeholder(self.placeholder)
                    .autofocus(self.autofocus)
                    .request_focus(self.request_focus)
                    .suggestions(true)
                    .navigation(true)
                    .embedded()
                    .width_full()
                    .min_width(0.);
                let editor = if self.restricted {
                    let editor = editor.padding(0.).padding_y(6.).padding_x(10.);
                    if rtl {
                        editor.padding_left(arrow_width)
                    } else {
                        editor.padding_right(arrow_width)
                    }
                } else {
                    editor
                };
                let (id, input) = editor.show_id(ui);
                let arrow = self.restricted && {
                    let arrow = button_base("Show options")
                        .keep_focus()
                        .width(arrow_width)
                        .height_full()
                        .padding(0.)
                        .align(Align::Center)
                        .justify(Justify::Center);
                    let arrow = if rtl {
                        arrow.absolute(0., 0.)
                    } else {
                        arrow.absolute_right(0., 0.)
                    };
                    arrow
                        .show_children(ui, |ui| {
                            icon(&plico::icons::CHEVRON_DOWN)
                                .size(spacing * 2.5, spacing * 2.5)
                                .color(Color::Muted)
                                .show(ui);
                        })
                        .clicked()
                };
                (id, input, arrow)
            });
        let (id, input, arrow) = response.inner;

        let mut result = SuggestionResponse::default();
        let mut select_all = std::mem::take(&mut state.select_all);
        if arrow {
            ui.set_focus(id);
            let open = !state.suggestions.open;
            state.suggestions.close();
            state.suggestions.open = open;
            state.filtering = false;
            select_all |= open;
        } else if !input.focused {
            state.suggestions.close();
            state.filtering = false;
        } else if input.changed && !input.composing {
            state.suggestions.open = true;
            state.filtering = true;
            state.suggestions.active = self.restricted.then_some(0);
        } else if input.pressed && !state.suggestions.open {
            state.suggestions.open = true;
            state.filtering = !self.restricted;
            select_all |= self.restricted;
        }
        if !self.restricted && input.changed {
            self.value.clone_from(&state.draft);
            result.changed = true;
        }
        let matches = if (state.suggestions.open
            || matches!(
                input.navigation(),
                Some(InputNavigation::Next | InputNavigation::Previous)
            ))
            && (self.restricted || !state.draft.trim().is_empty())
            && !input.composing
        {
            let query = if state.filtering || !self.restricted {
                state.draft.as_str()
            } else {
                ""
            };
            ranked_matches(self.options, query, |label| {
                self.restricted || label.to_lowercase() != query.to_lowercase()
            })
        } else {
            Vec::new()
        };
        // Selecting text after synchronization must preserve the popup's
        // current active option and expanded state.
        if select_all {
            select_editor_text(ui, id);
        }
        let picked =
            state
                .suggestions
                .show(ui, self.label.as_ref(), id, Some(field), &matches, input);
        if let Some(index) = picked {
            let value = self.options[index];
            result.changed |= *self.value != value;
            result.chosen = Some(index);
            value.clone_into(self.value);
            state.filtering = false;
            state.select_all = self.restricted;
            ui.request_rebuild();
        } else {
            result.submitted = !self.restricted && input.submitted;
            if self.restricted
                && !state.suggestions.open
                && !state.filtering
                && &state.draft != self.value
            {
                ui.request_rebuild();
            }
        }
        result
    }
}
