//! Public entry points for the built-in suggestion editors.
use super::{Mode, SuggestionResponse, suggestions};
use crate::prelude::*;

/// Configuration shared by the choice and free-text suggestion fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SuggestionFieldOptions<'a> {
    /// Hint displayed when the editor has no value.
    pub placeholder: &'a str,
    /// Override the theme-based default field width.
    pub width: Option<Length>,
    /// Focus the native editor when the field first mounts.
    pub autofocus: bool,
    /// Move focus to the native editor on this declaration.
    pub request_focus: bool,
}

/// A selection field with a transient query. Input that is not chosen is
/// discarded when the editor loses focus.
#[track_caller]
pub fn combobox(
    cx: &mut UiContext<'_>,
    label: &str,
    selected: &mut String,
    options: &[&str],
) -> SuggestionResponse {
    combobox_with(
        cx,
        label,
        selected,
        options,
        SuggestionFieldOptions::default(),
    )
}

/// Configure the combobox editor's width and focus.
#[track_caller]
pub fn combobox_with(
    cx: &mut UiContext<'_>,
    label: &str,
    selected: &mut String,
    options: &[&str],
    field: SuggestionFieldOptions<'_>,
) -> SuggestionResponse {
    suggestions(cx, label, selected, options, Mode::Choose, field)
}

/// A free-text field that suggests matching strings. Enter without a
/// highlighted option submits the user's text.
#[track_caller]
pub fn autocomplete(
    cx: &mut UiContext<'_>,
    label: &str,
    value: &mut String,
    options: &[&str],
) -> SuggestionResponse {
    autocomplete_with(cx, label, value, options, SuggestionFieldOptions::default())
}

/// Configure the autocomplete editor's width and focus.
#[track_caller]
pub fn autocomplete_with(
    cx: &mut UiContext<'_>,
    label: &str,
    value: &mut String,
    options: &[&str],
    field: SuggestionFieldOptions<'_>,
) -> SuggestionResponse {
    suggestions(cx, label, value, options, Mode::Complete, field)
}
