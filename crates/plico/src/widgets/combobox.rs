//! Combobox and Autocomplete follow MyGO ui/combobox.go,
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{Key, prelude::*};

use super::popup::visit_matches;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SuggestionResponse {
    changed: bool,
    submitted: bool,
    chosen: bool,
}

impl SuggestionResponse {
    pub const fn changed(self) -> bool {
        self.changed
    }
    pub const fn submitted(self) -> bool {
        self.submitted
    }
    pub const fn chosen(self) -> bool {
        self.chosen
    }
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
    suggestions(cx, label, selected, options, Mode::Choose)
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
    suggestions(cx, label, value, options, Mode::Complete)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Choose,
    Complete,
}

#[derive(Clone, PartialEq)]
struct Entry {
    revision: u64,
    seen: String,
    list: SuggestionList,
    open: bool,
    filtering: bool,
    highlight: Option<usize>,
    focus_next: bool,
}

impl Entry {
    fn close(&mut self) {
        self.open = false;
        self.filtering = false;
        self.highlight = None;
    }
}

fn write_buffer(buffer: &TextBuffer, text: &str) {
    if !buffer.with_value(|current| current == text) {
        buffer.set(text.to_owned().into());
    }
}

#[track_caller]
fn suggestions(
    cx: &mut UiContext<'_>,
    label: &str,
    value: &mut String,
    options: &[&str],
    mode: Mode,
) -> SuggestionResponse {
    let size = cx.theme().metrics;
    let width = size.space(if mode == Mode::Choose { 36 } else { 32 });
    column(cx)
        .width(width)
        .position(Position::Relative)
        .children(|cx| {
            let buffer = cx
                .state(|| {
                    let buffer = TextBuffer::new();
                    write_buffer(&buffer, value);
                    buffer
                })
                .get();
            let state = cx.state(|| Entry {
                revision: buffer.value_revision(),
                seen: value.clone(),
                list: SuggestionList::default(),
                open: false,
                filtering: false,
                highlight: None,
                focus_next: false,
            });
            let mut entry = state.get();
            let label_key = Key::Static("suggestion-editor");
            let mut result = SuggestionResponse::default();
            let mut typed = buffer.value_revision() != entry.revision;
            if entry.seen != *value {
                if mode == Mode::Complete || !entry.filtering {
                    write_buffer(&buffer, value);
                    typed = false;
                }
                entry.seen.clone_from(value);
            }
            let before_expanded = entry.list.is_open();
            let mut rebuild = false;
            let anchor = cx.anchor_token(label_key);
            let focus = std::mem::take(&mut entry.focus_next);
            let arrow_width = size.space(7);
            let input = text_input(cx, label, &buffer)
                .key(label_key)
                .width_percent(100.)
                .request_focus(focus)
                .suggestion_anchor(anchor, before_expanded);
            let input = if mode == Mode::Choose {
                input.padding_right(arrow_width)
            } else {
                input
            };
            let input = input.response();
            let arrow = mode == Mode::Choose
                && button_base(cx, "Show options")
                    .key("suggestion-arrow")
                    .position(Position::Absolute)
                    .inset_top(1.)
                    .inset_right(1.)
                    .width(arrow_width)
                    .height(size.control_height.saturating_sub(2))
                    .min_height(0.)
                    .padding(0.)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .tab_stop(false)
                    .keep_pointer_focus()
                    .children(|cx| {
                        icon(cx, &crate::icons::CHEVRON_DOWN).color(Color::Muted);
                    })
                    .response
                    .clicked();
            let query = buffer.text().unwrap_or_default();
            if !input.focused() && !arrow && !focus {
                entry.close();
                if mode == Mode::Choose {
                    write_buffer(&buffer, value);
                }
            } else if input.focused() && typed {
                if mode == Mode::Complete && *value != query {
                    value.clone_from(&query);
                    result.changed = true;
                }
                entry.open = true;
                entry.filtering = true;
                entry.highlight = (mode == Mode::Choose).then_some(0);
            }
            if arrow || input.clicked && !entry.open && mode == Mode::Choose {
                let open = !entry.open;
                entry.close();
                entry.open = open;
                entry.focus_next = arrow;
                if open {
                    buffer.edit(crate::InputEdit::SelectAll);
                }
                rebuild = true;
            }

            let navigating = matches!(
                input.navigation(),
                Some(InputNavigation::Previous | InputNavigation::Next)
            );
            let can_show = (entry.open || navigating)
                && (mode == Mode::Choose || (entry.filtering && !query.trim().is_empty()));
            let options: Vec<_> = if can_show {
                options
                    .iter()
                    .enumerate()
                    .map(|(index, &label)| SelectOption::new(index, (), label))
                    .collect()
            } else {
                Vec::new()
            };
            let mut matches = Vec::new();
            if can_show {
                let query = if entry.filtering { query.as_str() } else { "" };
                visit_matches(&options, query, |option| {
                    if mode == Mode::Choose || option.label.to_lowercase() != query.to_lowercase() {
                        matches.push(option);
                    }
                });
            }
            if input.navigation() == Some(InputNavigation::Cancel) {
                entry.close();
            } else if let Some(next) =
                move_highlight(entry.highlight, input.navigation(), matches.len())
            {
                entry.open = true;
                entry.highlight = Some(next);
            }
            entry.highlight = entry.highlight.filter(|&index| index < matches.len());
            let options = if entry.open { matches.as_slice() } else { &[] };
            let visible = !options.is_empty();
            let (picked, pointed) = entry.list.show(
                cx,
                anchor,
                f32::from(width),
                options,
                entry.highlight,
                input.submitted(),
            );
            if let Some(option) = picked {
                result.chosen = true;
                result.changed |= *value != option;
                *value = option.to_owned();
                write_buffer(&buffer, value);
                if mode == Mode::Choose {
                    buffer.edit(crate::InputEdit::SelectAll);
                }
                entry.close();
                rebuild = true;
            } else {
                result.submitted = mode == Mode::Complete && input.submitted();
                if let Some(index) = pointed
                    && entry.highlight != Some(index)
                {
                    entry.highlight = Some(index);
                    rebuild = true;
                }
            }
            entry.seen.clone_from(value);
            rebuild |= before_expanded != visible;
            if rebuild {
                cx.request_rebuild();
            }
            entry.revision = buffer.value_revision();
            state.commit(entry);
            result
        })
        .inner
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct SuggestionList {
    popup: PopoverState,
    pointer: Option<(f64, f64)>,
}

impl SuggestionList {
    pub(super) fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub(super) fn show<'a>(
        &mut self,
        cx: &mut UiContext<'_>,
        anchor: u64,
        width: f32,
        matches: &[&SelectOption<'a, ()>],
        highlight: Option<usize>,
        submit: bool,
    ) -> (Option<&'a str>, Option<usize>) {
        let visible = !matches.is_empty();
        let mut picked = if visible && submit {
            highlight.and_then(|index| matches.get(index).map(|option| option.label))
        } else {
            None
        };
        if visible {
            self.popup.open();
        } else {
            self.popup.close();
        }
        let pointer = if visible { cx.pointer_position() } else { None };
        let moved = pointer != self.pointer;
        self.pointer = pointer;
        let highlighted = highlight;
        let mut pointed = None;
        let size = cx.theme().metrics;
        let row_height = f32::from(size.control_height);
        cx.input_suggestions(&mut self.popup, anchor, width)
            .children(|cx| {
                for (index, option) in matches.iter().enumerate() {
                    let on = highlighted == Some(index);
                    let item = button_base(cx, option.label)
                        .key(option.key)
                        .semantic_role(crate::WidgetRole::Option)
                        .selected(on)
                        .tab_stop(false)
                        .keep_pointer_focus()
                        .width_percent(100.)
                        .height(row_height)
                        .align(Align::Center)
                        .padding_x(f32::from(size.spacing) * 2.5)
                        .padding_y(f32::from(size.spacing) * 1.5)
                        .radius(f32::from(size.radius));
                    let item = if on {
                        item.background(Color::Accent)
                    } else {
                        item
                    };
                    let response = item
                        .children(|cx| {
                            text(cx, option.label)
                                .color(if on {
                                    Color::OnAccent
                                } else {
                                    Color::Foreground
                                })
                                .ellipsis(true);
                        })
                        .response;
                    if response.clicked() {
                        picked = Some(option.label);
                    }
                    if moved && response.hovered() {
                        pointed = Some(index);
                    }
                }
            });
        (picked, pointed)
    }
}

pub(super) fn move_highlight(
    highlighted: Option<usize>,
    navigation: Option<InputNavigation>,
    count: usize,
) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match navigation {
        Some(InputNavigation::Next) => Some(highlighted.map_or(0, |index| (index + 1).min(last))),
        Some(InputNavigation::Previous) => {
            Some(highlighted.map_or(last, |index| index.saturating_sub(1).min(last)))
        }
        _ => None,
    }
}
