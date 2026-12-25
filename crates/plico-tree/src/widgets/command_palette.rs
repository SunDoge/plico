//! Retained port of MyGO's ui/command/command.go (MIT, revision e577a4d7).

use std::rc::Rc;

use plico::{InputNavigation, Localizer, Shortcut, widgets::command::CommandSearch};
use plico_renderer::SemanticRole;

use crate::{Align, Color, NodeId, Ui};

use super::{
    button_base, column, modal, scroll,
    suggestions::update_editor,
    text, text_input,
    virtual_list::{RowWindow, virtual_rows},
};

pub use plico::widgets::command::{CommandItem, CommandPalette};

struct Props<'a> {
    state: &'a mut CommandPalette,
    items: &'a [CommandItem],
}

#[derive(Default)]
struct Session {
    search: CommandSearch,
    shown: bool,
    row_height: f32,
}

/// Declare a searchable modal palette and return the activated command ID once.
pub fn command_palette(
    ui: &mut Ui<'_>,
    state: &mut CommandPalette,
    items: &[CommandItem],
) -> Option<String> {
    ui.local(Session::default, |session, ui| {
        session.show(ui, Props { state, items })
    })
}

impl Session {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>, props: Props<'_>) -> Option<String> {
        let Props { state, items } = props;
        if !state.open {
            if std::mem::take(&mut self.shown) {
                state.query.clear();
            }
            return None;
        }
        let opening = !std::mem::replace(&mut self.shown, true);
        let locale = ui.env::<Rc<dyn Localizer>>().cloned();
        let translate = |key, fallback| {
            locale.as_ref().map_or_else(|| String::from(fallback), |catalog| catalog.text(key, fallback).into_owned())
        };
        let search = translate("search-placeholder", "Search");
        let no_results = translate("command-no-results", "No results");
        let label = default_text(&state.label, &search);
        let placeholder = default_text(&state.placeholder, &search);
        let empty = default_text(&state.empty_text, &no_results);
        let metrics = ui.theme().metrics;
        let height = positive_or(state.height, 320.)
            .min((ui.viewport_size()[1] - 58. - f32::from(metrics.control_height)).max(1.));
        // Match the layout's resolved row height when computing spacer and reveal offsets.
        let row_height = (f32::from(metrics.font_size) * 1.5 + 28.).round().max(48.);
        let resized = self.row_height != row_height;
        self.row_height = row_height;
        let response = modal(label, true).width(positive_or(state.width, 560.)).padding(8.).gap(8.).radius(12.)
            .background(Color::Surface).backdrop_alpha(89).show(ui, |ui| {
                let (editor, input) = text_input(label, &mut state.query).placeholder(placeholder)
                    .request_focus(opening).suggestions(true).navigation(true).width_full().show_id(ui);
                if input.navigation() == Some(InputNavigation::Cancel) {
                    return (true, None);
                }
                let refreshed = self.search.refresh(items, &state.query, opening);
                let moved = self.search.step(input.navigation());
                let selected = self.search.selected();
                let results = self.search.matches();
                if input.submitted()
                    && let Some(index) = selected
                {
                    return (true, Some(items[results[index]].id.clone()));
                }
                let mut active = None;
                let mut picked = None;
                let viewport = if resized && !opening {
                    scroll().scroll_to(selected.unwrap_or(0) as f32 * row_height)
                } else {
                    scroll().reveal_item(selected.filter(|_| refreshed || moved), row_height)
                };
                let viewport = viewport.named_semantics(SemanticRole::ListBox, label);
                let list = if results.is_empty() {
                    ui.container(viewport.width_full().height(height).padding(12.), |ui| {
                        text(empty).color(Color::Muted).status().show(ui);
                    }).0
                } else {
                    virtual_rows(
                        ui,
                        viewport,
                        results.len(),
                        row_height,
                        RowWindow::new(Some(height)),
                        &|index| crate::Key::of(items[results[index]].id.as_str()),
                        &mut |ui, index| {
                            let item = &items[results[index]];
                            let chosen = selected == Some(index);
                            let (row, clicked) =
                                command_row(ui, item, chosen, index, results.len());
                            if chosen {
                                active = Some(row);
                            }
                            if clicked {
                                picked = Some(item.id.clone());
                            }
                        },
                    ).0
                };
                update_editor(ui, editor, |widget| {
                    widget.set_suggestion_popup(true, active, Some(list))
                });
                (picked.is_some(), picked)
            });
        let dismissed = response.dismissed();
        let (close, picked) = response.inner.unwrap_or_default();
        if close || dismissed {
            state.open = false;
            state.query.clear();
            self.shown = false;
            ui.request_rebuild();
        }
        picked
    }
}

#[rustfmt::skip]
fn command_row(
    ui: &mut Ui<'_>,
    item: &CommandItem,
    selected: bool,
    index: usize,
    count: usize,
) -> (NodeId, bool) {
    let shortcut = item.shortcut.map(Shortcut::label);
    let foreground = if selected { Color::OnAccent } else { Color::Foreground };
    let detail = if selected { foreground } else { Color::Muted };
    let mut row = button_base(&item.title).command_option(index, count, selected).disabled(item.disabled).size_full()
        .min_height(0.).padding_x(10.).padding_y(5.).align(Align::Center).gap(12.).radius(6.);
    if let Some(shortcut) = &shortcut {
        row = row.aria_shortcut(shortcut.as_str());
    }
    if !item.detail.is_empty() {
        row = row.aria_value(item.detail.as_str());
    }
    let row = if selected {
        row.background(Color::Accent).hover_background(Color::Accent)
    } else {
        row.hover_background(Color::ControlHover)
    };
    let (id, response) = row.show_children_id(ui, |ui| {
        column().grow(1.).min_width(0.).show(ui, |ui| {
            text(&item.title).weight(500).color(foreground).ellipsis(true).semantic_hidden().show(ui);
            if !item.detail.is_empty() {
                text(&item.detail).font_size(12.).color(detail).ellipsis(true).semantic_hidden().show(ui);
            }
        });
        if let Some(shortcut) = &shortcut {
            text(shortcut).font_size(12.).color(foreground).semantic_hidden().show(ui);
        }
    });
    (id, response.clicked())
}

fn positive_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0. {
        value
    } else {
        fallback
    }
}

fn default_text<'a>(custom: &'a str, fallback: &'a str) -> &'a str {
    if custom.is_empty() { fallback } else { custom }
}
