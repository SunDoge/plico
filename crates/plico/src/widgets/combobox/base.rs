//! Application-drawn editable choices, following MyGO ui/combobox.go.
use super::{SuggestionList, move_highlight};
use crate::{Input, InputResponse, Key, Style, prelude::*};

/// Input and popup configuration for an application-styled editable combobox.
pub struct ComboboxBase<'u, 'e, 't> {
    cx: &'u mut UiContext<'e>,
    key: Key,
    label: &'t str,
    query: &'t mut String,
    open: Option<&'t mut bool>,
    panel: Style,
    empty_message: Option<&'t str>,
}

/// The query stays bound to the editor. Choosing an option reports its value
/// separately so the application can decide which text to place in the editor.
pub struct ComboboxResult<'a> {
    pub chosen: Option<&'a str>,
    pub changed: bool,
    pub submitted: bool,
    pub filtering: bool,
}

pub fn combobox_base<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: &'t str,
    query: &'t mut String,
) -> ComboboxBase<'u, 'e, 't> {
    let key = cx.engine.auto_key(cx.parent);
    let max_height = f32::from(cx.theme().metrics.space(70));
    ComboboxBase {
        cx,
        key,
        label,
        query,
        open: None,
        panel: Style {
            scroll_y: true,
            max_height: Some(max_height),
            ..Default::default()
        },
        empty_message: None,
    }
}

impl crate::ImplicitKey for ComboboxBase<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
}

#[derive(Default, Clone, PartialEq)]
struct State {
    list: SuggestionList,
    open: bool,
    filtering: bool,
    highlight: Option<usize>,
    empty: bool,
}

impl<'t> ComboboxBase<'_, '_, 't> {
    pub fn open(mut self, open: &'t mut bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn panel_style(mut self, style: Style) -> Self {
        self.panel = style;
        self
    }

    /// Display and announce this text when the open list has no matches.
    pub fn empty_message(mut self, message: &'t str) -> Self {
        self.empty_message = (!message.is_empty()).then_some(message);
        self
    }

    /// Build the editor and the visible option faces. The options callback gets
    /// the current query and whether the user typed it since the popup opened.
    pub fn show<'a>(
        self,
        editor: impl FnOnce(Input<'_, '_, '_>) -> InputResponse,
        options: impl FnOnce(&str, bool) -> Vec<&'a str>,
        mut face: impl FnMut(crate::ButtonBase<'_, '_, '_>, &str, bool) -> Response,
    ) -> ComboboxResult<'a> {
        let Self {
            cx,
            key,
            label,
            query,
            open,
            mut panel,
            empty_message,
        } = self;
        cx.keyed(key, |cx| {
            let local = cx.state(State::default);
            let mut state = local.get();
            let expanded = state.list.is_open();
            let requested = open.as_deref().copied().filter(|&o| o != state.open);
            let editor_key = Key::Static("editor");
            let anchor = cx.anchor_token(editor_key);
            let input = text_input_base(cx, label, query)
                .key(editor_key)
                .suggestion_anchor(anchor, expanded)
                .request_focus(requested == Some(true));
            let input = editor(if state.open {
                input.cancel_on_escape()
            } else {
                input
            });
            let was_open = state.open;
            if let Some(o) = requested {
                state.open = o;
                state.filtering = false;
                state.highlight = None;
            } else if !input.focused() || input.navigation() == Some(InputNavigation::Cancel) {
                state.open = false;
                state.filtering = false;
                state.highlight = None;
            } else if input.changed() {
                state.open = true;
                state.filtering = true;
                state.highlight = Some(0);
            } else if input.clicked
                || matches!(
                    input.navigation(),
                    Some(InputNavigation::Next | InputNavigation::Previous)
                )
            {
                state.open = true;
            }
            let values = if state.open {
                options(query, state.filtering)
            } else {
                Vec::new()
            };
            let items: Vec<_> = values
                .into_iter()
                .enumerate()
                .map(|(i, v)| SelectOption::new(i, (), v))
                .collect();
            let matches: Vec<_> = items.iter().collect();
            let count = matches.len();
            if let Some(next) = move_highlight(state.highlight, input.navigation(), count, was_open)
            {
                state.highlight = Some(next);
            }
            state.highlight = state
                .highlight
                .zip(count.checked_sub(1))
                .map(|(i, last)| i.min(last));
            let empty = empty_message.filter(|_| state.open && count == 0);
            if !state.empty
                && let Some(message) = empty
            {
                cx.announce(message);
            }
            state.empty = empty.is_some();
            let highlighted = state.highlight;
            panel.layout.direction = cx.inherited.layout.direction;
            let (chosen, pointed) = state.list.show_rows(
                cx,
                anchor,
                cx.viewport_width(),
                super::list::Rows {
                    matches: &matches,
                    highlight: highlighted,
                    submit: input.submitted(),
                    panel: Some(panel),
                    empty_message: empty,
                },
                |item, label, on, _| face(item, label, on),
            );
            if chosen.is_some() {
                state.open = false;
                state.filtering = false;
                state.highlight = None;
            } else if pointed.is_some() {
                state.highlight = pointed;
            }
            // Focus requests take effect in the host after declaration. An immediate
            // rebuild here could observe stale focus and close a newly opened list.
            if chosen.is_some()
                || highlighted != state.highlight
                || (expanded != state.list.is_open() || was_open != state.open)
                    && (requested != Some(true) || input.focused())
            {
                cx.request_rebuild();
            }
            if let Some(open) = open {
                *open = state.open;
            }
            let filtering = state.filtering;
            local.commit(state);
            ComboboxResult {
                chosen,
                changed: input.changed(),
                submitted: input.submitted() && chosen.is_none(),
                filtering,
            }
        })
    }
}
