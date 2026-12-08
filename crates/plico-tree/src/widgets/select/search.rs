//! Search ranking follows MyGO ui/combobox.go: prefix matches precede
//! substring matches and equal-ranked options preserve their original order.

use crate::{
    Key, NodeId, Ui,
    widgets::{InputNavigation, text_input},
};

use super::{SelectOption, State};
use crate::{Color, widgets::text};

pub(super) struct SearchFrame<'a, T> {
    pub(super) editor: NodeId,
    pub(super) options: Vec<&'a SelectOption<'a, T>>,
    pub(super) choice: Option<Key>,
    pub(super) dismissed: bool,
}

pub(super) fn show<'a, T>(
    ui: &mut Ui<'_>,
    state: &mut State,
    options: &'a [SelectOption<'_, T>],
    query: &mut String,
    focus_on_open: bool,
) -> SearchFrame<'a, T> {
    let (editor, input) = search_input(ui, query, focus_on_open);
    let dismissed = std::mem::replace(&mut state.search_had_focus, input.focused) && !input.focused;
    let options = matches(options, query);
    if input.changed {
        state.active = None;
    }
    let mut choice = None;
    if !input.composing {
        state.active = navigate(state.active, input.navigation, &options);
        if input.submitted {
            choice = state.active.or_else(|| {
                options
                    .iter()
                    .find(|option| !option.disabled)
                    .map(|option| option.key)
            });
        }
    }
    if options.is_empty() {
        let label = ui
            .tr("select-no-results", "No matching options")
            .into_owned();
        text(label).color(Color::Muted).show(ui);
    }
    SearchFrame {
        editor,
        options,
        choice,
        dismissed,
    }
}

fn search_input(
    ui: &mut Ui<'_>,
    query: &mut String,
    focus_on_open: bool,
) -> (NodeId, crate::widgets::TextInputResponse) {
    let label = ui.tr("select-search", "Search options").into_owned();
    let placeholder = ui.tr("select-search-placeholder", "Search…").into_owned();
    text_input(label, query)
        .placeholder(placeholder)
        .width_full()
        .search(true)
        .request_focus(focus_on_open)
        .rebuild_on_focus(true)
        .navigation(true)
        .show_id(ui)
}

fn matches<'a, T>(options: &'a [SelectOption<'_, T>], query: &str) -> Vec<&'a SelectOption<'a, T>> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return options.iter().collect();
    }
    let mut matches = Vec::new();
    let mut contains = Vec::new();
    for option in options {
        let position = if option.label.is_ascii() {
            option
                .label
                .as_bytes()
                .windows(query.len())
                .position(|part| part.eq_ignore_ascii_case(query.as_bytes()))
        } else {
            option.label.to_lowercase().find(&query)
        };
        match position {
            Some(0) => matches.push(option),
            Some(_) => contains.push(option),
            None => {}
        }
    }
    matches.extend(contains);
    matches
}

fn navigate<T>(
    active: Option<Key>,
    direction: Option<InputNavigation>,
    options: &[&SelectOption<'_, T>],
) -> Option<Key> {
    let position = active.and_then(|key| {
        options
            .iter()
            .position(|option| option.key == key && !option.disabled)
    });
    match direction {
        Some(InputNavigation::Next) => options[position.map_or(0, |index| index + 1)..]
            .iter()
            .find(|option| !option.disabled)
            .map(|option| option.key)
            .or(active),
        Some(InputNavigation::Previous) => options[..position.unwrap_or(options.len())]
            .iter()
            .rev()
            .find(|option| !option.disabled)
            .map(|option| option.key)
            .or(active),
        _ => position.map(|index| options[index].key),
    }
}
