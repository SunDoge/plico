use std::{borrow::Cow, collections::HashMap};

use crate::widgets::{InputNavigation, button_base, icon, row, text, text_input};
use crate::{Align, Color, Justify, Length, Ui};

use super::{Suggestions, ranked_matches};

/// Tag editor with free-form entries and optional suggestions.
#[must_use = "call .show(ui) to render"]
pub struct TokenField<'a> {
    label: Cow<'a, str>,
    tokens: &'a mut Vec<String>,
    options: &'a [&'a str],
    query: Option<&'a mut String>,
    placeholder: Cow<'a, str>,
    width: Length,
}

pub fn token_field<'a>(
    label: impl Into<Cow<'a, str>>,
    tokens: &'a mut Vec<String>,
    options: &'a [&'a str],
) -> TokenField<'a> {
    TokenField {
        label: label.into(),
        tokens,
        options,
        query: None,
        placeholder: "".into(),
        width: Length::Percent(100.),
    }
}

impl<'a> TokenField<'a> {
    pub fn query(mut self, value: &'a mut String) -> Self {
        self.query = Some(value);
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<Cow<'a, str>>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Returns whether the token list changed.
    #[track_caller]
    pub fn show(mut self, ui: &mut Ui<'_>) -> bool {
        ui.local(
            <(String, Suggestions)>::default,
            |(draft, suggestions), ui| {
                let query = self.query.take().unwrap_or(draft);
                self.declare(ui, query, suggestions)
            },
        )
    }

    fn declare(self, ui: &mut Ui<'_>, draft: &mut String, suggestions: &mut Suggestions) -> bool {
        let metrics = ui.theme().metrics;
        let gap = f32::from(metrics.spacing);
        let suggested = !self.options.is_empty();
        let (field, response) = row()
            .width(self.width)
            .max_width(Length::Percent(100.))
            .padding(gap)
            .gap(gap)
            .radius(f32::from(metrics.radius))
            .background(Color::Surface)
            .border(1., Color::Border)
            .align(Align::Center)
            .wrap(true)
            .show_id(ui, |ui| {
                let remove = chips(ui, self.tokens, gap);
                let (id, input) = text_input(self.label.as_ref(), draft)
                    .key("editor")
                    .placeholder(self.placeholder)
                    .navigation(true)
                    .suggestions(suggested)
                    .embedded()
                    .padding_zero()
                    .width(0.)
                    .grow(1.)
                    .min_width(gap * 20.)
                    .height(f32::from(metrics.control_height) - gap)
                    .show_id(ui);
                (id, input, remove)
            });
        let (editor, input, remove) = response.inner;

        let mut changed = false;
        if let Some(index) = remove {
            self.tokens.remove(index);
            changed = true;
        }
        let mut draft_changed = false;
        if input.changed && !input.composing {
            if let Some((completed, leftover)) = draft.rsplit_once(',') {
                for value in completed.split(',') {
                    changed |= add(self.tokens, value);
                }
                *draft = leftover.to_owned();
                draft_changed = true;
            }
            suggestions.open = suggested && input.focused;
            suggestions.active = None;
        } else if !input.focused {
            suggestions.close();
        }
        if input.navigation() == Some(InputNavigation::EmptyBackspace) {
            changed |= self.tokens.pop().is_some();
        }
        let options = if suggested && input.focused && !input.composing && !draft.trim().is_empty()
        {
            ranked_matches(self.options, draft, |label| {
                !self.tokens.iter().any(|value| value == label)
            })
        } else {
            Vec::new()
        };
        let picked = suggestions.show(ui, &self.label, editor, Some(field), &options, input);
        if let Some(index) = picked {
            changed |= add(self.tokens, self.options[index]);
            draft.clear();
            draft_changed = true;
        } else if input.submitted {
            changed |= add(self.tokens, draft);
            draft.clear();
            suggestions.close();
            draft_changed = true;
        }
        if changed || draft_changed {
            ui.request_rebuild();
        }
        changed
    }
}

fn chips(ui: &mut Ui<'_>, tokens: &[String], gap: f32) -> Option<usize> {
    let mut removed = None;
    let mut seen = HashMap::new();
    let radius = f32::from(ui.theme().metrics.radius);
    for (index, token) in tokens.iter().enumerate() {
        let occurrence = seen.entry(token).or_insert(0usize);
        let clicked = row()
            .key((token, *occurrence))
            .padding_left(gap * 2.)
            .padding_right(gap)
            .padding_y(gap * 0.25)
            .gap(gap)
            .radius(radius)
            .background(Color::ControlPressed)
            .align(Align::Center)
            .shrink(0.)
            .show(ui, |ui| {
                text(token.as_str()).show(ui);
                button_base(format!("Remove {token}"))
                    .keep_focus()
                    .size(gap * 3.5, gap * 3.5)
                    .padding(0.)
                    .radius(gap)
                    .hover_background(Color::ControlHover)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .show_children(ui, |ui| {
                        icon(&plico::icons::X)
                            .size(gap * 2., gap * 2.)
                            .color(Color::Muted)
                            .show(ui);
                    })
                    .clicked()
            })
            .inner;
        *occurrence += 1;
        if clicked {
            removed = Some(index);
        }
    }
    removed
}

fn add(tokens: &mut Vec<String>, value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || tokens.iter().any(|token| token == value) {
        return false;
    }
    tokens.push(value.to_owned());
    true
}
