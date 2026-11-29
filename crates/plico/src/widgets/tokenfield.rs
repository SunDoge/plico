//! TokenField follows MyGO ui/combobox.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{Key, Layout, WidgetRole, macro_support::StableHasher, prelude::*};
use std::collections::HashMap;

use super::{
    combobox::{SuggestionList, clamp_highlight, move_highlight, opens_suggestions},
    popup::visit_matches,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TokenFieldResponse {
    tokens_changed: bool,
    query_changed: bool,
}

impl TokenFieldResponse {
    pub const fn changed(self) -> bool {
        self.tokens_changed || self.query_changed
    }

    pub const fn tokens_changed(self) -> bool {
        self.tokens_changed
    }

    pub const fn query_changed(self) -> bool {
        self.query_changed
    }
}

#[derive(Clone, Default, PartialEq)]
struct Entry {
    revision: u64,
    published: String,
    list: SuggestionList,
    open: bool,
    filtering: bool,
    highlight: Option<usize>,
}

/// A wrapping editor for tags or recipients. Enter or a comma adds a token.
/// Backspace on an empty editor removes the last token.
pub fn token_field<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: &'t str,
    tokens: &'t mut Vec<String>,
    suggestions: &'t [&'t str],
) -> TokenField<'u, 'e, 't> {
    let metrics = cx.theme().metrics;
    TokenField {
        field: cx
            .input_field()
            .wrap(true)
            .gap(f32::from(metrics.spacing) * 1.5)
            .padding_y(f32::from(metrics.spacing) * 1.5)
            .padding_x(f32::from(metrics.spacing) * 2.5)
            .semantic_role(WidgetRole::Group)
            .semantic_label(label),
        label,
        tokens,
        suggestions,
        query: None,
        placeholder: "",
        autofocus: false,
        focus: false,
    }
}

#[must_use = "call response to declare the field"]
pub struct TokenField<'u, 'e, 't> {
    field: Layout<'u, 'e>,
    label: &'t str,
    tokens: &'t mut Vec<String>,
    suggestions: &'t [&'t str],
    query: Option<&'t mut String>,
    placeholder: &'t str,
    autofocus: bool,
    focus: bool,
}

impl ImplicitKey for TokenField<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.field.key_of()
    }
    fn set_key(mut self, key: Key) -> Self {
        self.field = self.field.set_key(key);
        self
    }
}

impl<'t> TokenField<'_, '_, 't> {
    /// Set the width shared by the wrapping chips, draft editor and popup anchor.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.field = self.field.width(width);
        self
    }

    pub fn placeholder(mut self, placeholder: &'t str) -> Self {
        self.placeholder = placeholder;
        self
    }

    /// Focus the draft editor when the field first mounts.
    pub fn autofocus(mut self, enabled: bool) -> Self {
        self.autofocus = enabled;
        self
    }

    /// Request focus for the draft editor on this declaration.
    pub fn request_focus(mut self, requested: bool) -> Self {
        self.focus = requested;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field = self.field.disabled(disabled);
        self
    }

    /// Bind the editor's draft. The application supplies pre-matched
    /// suggestions in their desired order, with no additional text filtering.
    pub fn query(mut self, query: &'t mut String) -> Self {
        self.query = Some(query);
        self
    }

    pub fn response(self) -> TokenFieldResponse {
        let (field, anchor) = self.field.popup_anchor();
        field
            .children(|cx| {
                let buffer = cx.state(TextBuffer::new).get();
                let state = cx.state(Entry::default);
                let mut entry = state.get();
                let was_open = entry.open;
                let mut result = TokenFieldResponse::default();
                let bound = self.query;
                let external = bound
                    .as_deref()
                    .is_some_and(|query| *query != entry.published);
                if external && let Some(query) = bound.as_deref() {
                    buffer.set(query.clone().into());
                    entry.revision = buffer.value_revision();
                    entry.published.clone_from(query);
                    entry.filtering = !query.trim().is_empty();
                    entry.open = entry.filtering;
                    entry.highlight = None;
                }
                let metrics = cx.theme().metrics;
                let mut remove = None;
                let mut counts = HashMap::<&str, u32>::new();
                for (index, token) in self.tokens.iter().enumerate() {
                    let occurrence = counts.entry(token.as_str()).or_default();
                    let mut hash = StableHasher::new();
                    hash.write(token.as_bytes());
                    hash.write_u64(u64::from(*occurrence));
                    *occurrence += 1;
                    if chip(cx, hash.finish(), token) {
                        remove = Some(index);
                    }
                }
                if let Some(index) = remove {
                    self.tokens.remove(index);
                    result.tokens_changed = true;
                }
                let expanded = entry.list.is_open();
                let accept_suggestions = bound.is_some() || !self.suggestions.is_empty();
                let input = text_input(cx, self.label, &buffer)
                    .key("token-editor")
                    .autofocus(self.autofocus)
                    .request_focus(self.focus)
                    .placeholder(self.placeholder)
                    .unstyled()
                    .grow(1.)
                    .min_width(metrics.space(20))
                    .empty_backspace();
                let input = if accept_suggestions {
                    input.suggestions_in(anchor, expanded)
                } else {
                    input
                };
                let input = if entry.open && accept_suggestions {
                    input.cancel_on_escape()
                } else {
                    input
                }
                .response();

                let typed = entry.revision != buffer.value_revision();
                let mut draft = buffer.text().unwrap_or_default();
                if (typed || external)
                    && let Some((complete, rest)) = draft.rsplit_once(',')
                {
                    for token in complete.split(',') {
                        result.tokens_changed |= add(self.tokens, token);
                    }
                    draft = rest.to_owned();
                    buffer.set(draft.clone().into());
                }
                if typed {
                    entry.open = true;
                    entry.filtering = true;
                    entry.highlight = None;
                }
                if input.navigation() == Some(InputNavigation::EmptyBackspace) {
                    result.tokens_changed |= self.tokens.pop().is_some();
                }
                if !input.focused() || input.navigation() == Some(InputNavigation::Cancel) {
                    entry.open = false;
                    entry.filtering = false;
                    entry.highlight = None;
                } else if opens_suggestions(input) {
                    entry.open = true;
                }

                let options: Vec<_> = if entry.filtering && !draft.trim().is_empty() {
                    self.suggestions
                        .iter()
                        .enumerate()
                        .filter(|(_, label)| !self.tokens.iter().any(|token| token == **label))
                        .map(|(index, &label)| SelectOption::new(index, (), label))
                        .collect()
                } else {
                    Vec::new()
                };
                let mut matches = Vec::new();
                if bound.is_some() {
                    matches.extend(options.iter());
                } else {
                    visit_matches(&options, &draft, |option| matches.push(option));
                }
                entry.highlight = clamp_highlight(entry.highlight, matches.len());
                if let Some(next) =
                    move_highlight(entry.highlight, input.navigation(), matches.len(), was_open)
                {
                    entry.highlight = Some(next);
                }
                let (picked, pointed) = entry.list.show(
                    cx,
                    anchor,
                    cx.viewport_width(),
                    &matches,
                    entry.highlight,
                    input.submitted(),
                );
                if let Some(token) = picked.or_else(|| input.submitted().then_some(draft.as_str()))
                {
                    result.tokens_changed |= add(self.tokens, token);
                    buffer.clear();
                    draft.clear();
                    entry.open = false;
                    entry.filtering = false;
                    entry.highlight = None;
                } else if let Some(index) = pointed
                    && entry.highlight != Some(index)
                {
                    entry.highlight = Some(index);
                    cx.request_rebuild();
                }
                if let Some(query) = bound {
                    if *query != draft {
                        query.clone_from(&draft);
                        result.query_changed = true;
                    }
                    entry.published.clone_from(query);
                }
                if was_open != entry.open
                    || result.tokens_changed
                    || entry.list.is_open() != expanded
                    || (input.submitted() || picked.is_some()) && !matches.is_empty()
                {
                    cx.request_rebuild();
                }
                entry.revision = buffer.value_revision();
                state.commit(entry);
                result
            })
            .inner
    }
}

fn add(tokens: &mut Vec<String>, value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || tokens.iter().any(|token| token == value) {
        return false;
    }
    tokens.push(value.into());
    true
}

#[component]
#[rustfmt::skip]
fn chip(cx: &mut UiContext<'_>, key: u64, token: &str) -> bool {
    let metrics = cx.theme().metrics;
    let spacing = f32::from(metrics.spacing);
    let (left, right) = match cx.inherited.layout.direction {
        Direction::Ltr => (metrics.space(2), metrics.space(1)),
        Direction::Rtl => (metrics.space(1), metrics.space(2)),
    };
    row(cx).key(key).align(Align::Center).gap(spacing).shrink(0.).max_width(percent(100.)).padding_y(spacing * 0.25)
        .padding_left(left).padding_right(right).radius(f32::from(metrics.radius)).background(Color::ControlPressed)
        .children(|cx| {
        text(cx, token).min_width(0.).ellipsis(true);
        let side = spacing * 3.5;
        button_base(cx, cx.localizer().remove_token(token)).width(side).height(side).min_height(0.).padding(0.)
            .shrink(0.).align(Align::Center).justify(Justify::Center).tab_stop(false).keep_pointer_focus()
            .radius(spacing).hover_background(Color::ControlHover).children(|cx| {
            super::field_mark::draw_cross(cx, side, Color::Muted, 1.25);
        }).response.clicked()
    }).inner
}
