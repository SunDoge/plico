//! Search ranking follows MyGO ui/combobox.go: prefix matches precede
//! substring matches and equal-ranked options preserve their original order.

use crate::{
    Key, NodeId, Ui,
    widgets::{InputNavigation, option_rows::rank_matches, text_input},
};

use super::{Direction, Options, SelectOption, State};
use crate::{Color, widgets::text};

// Keep the text editor out of selects without a filter.
pub(super) type Filter<'a, T> = (
    &'a mut String,
    for<'b> fn(
        &mut Ui<'_>,
        &mut State,
        &'b [SelectOption<'b, T>],
        &mut String,
        bool,
    ) -> SearchFrame<'b, T>,
);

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
    let options = rank_matches(options.iter().map(|option| (option.label, option)), query);
    if input.changed {
        state.active = None;
    }
    let mut choice = None;
    if !input.composing {
        let matches = Options::Filtered(&options);
        let active = state
            .active
            .filter(|key| options.iter().any(|o| o.key == *key && !o.disabled));
        state.active = match input.navigation {
            Some(InputNavigation::Next) => matches.navigate(active, Direction::Next),
            Some(InputNavigation::Previous) => matches.navigate(active, Direction::Previous),
            _ => active,
        };
        if input.submitted {
            choice = state
                .active
                .or_else(|| matches.navigate(None, Direction::First));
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
