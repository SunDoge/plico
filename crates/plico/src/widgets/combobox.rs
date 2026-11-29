//! Combobox and Autocomplete follow MyGO ui/combobox.go,
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{Key, prelude::*};

use super::popup::visit_matches;
mod list;
pub(super) use list::{SuggestionList, move_highlight};
mod base;
pub use base::{ComboboxBase, ComboboxResult, combobox_base};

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
            let was_open = entry.open;
            let before_expanded = entry.list.is_open();
            let mut rebuild = false;
            let anchor = cx.anchor_token(label_key);
            let focus = std::mem::take(&mut entry.focus_next);
            let arrow_width = size.space(7);
            let rtl = cx.inherited.layout.direction == Direction::Rtl;
            let input = text_input(cx, label, &buffer)
                .key(label_key)
                .width_percent(100.)
                .request_focus(focus)
                .suggestion_anchor(anchor, before_expanded);
            let input = if mode == Mode::Choose {
                if rtl {
                    input.padding_left(arrow_width)
                } else {
                    input.padding_right(arrow_width)
                }
            } else {
                input
            };
            let input = if entry.open {
                input.cancel_on_escape()
            } else {
                input
            }
            .response();
            let arrow = mode == Mode::Choose && {
                let arrow = button_base(cx, "Show options")
                    .key("suggestion-arrow")
                    .position(Position::Absolute)
                    .inset_top(1.);
                let arrow = if rtl {
                    arrow.inset_left(1.)
                } else {
                    arrow.inset_right(1.)
                };
                arrow
                    .width(arrow_width)
                    .height(size.control_height.saturating_sub(2))
                    .min_height(0.)
                    .padding(0.)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .tab_stop(false)
                    .keep_pointer_focus()
                    .children(|cx| {
                        // MyGO ui/combobox.go::chevronDown, in logical pixels.
                        let side = f32::from(size.spacing) * 2.5;
                        column(cx)
                            .width(side)
                            .height(side)
                            .semantic_hidden(true)
                            .children(|cx| {
                                let side = f64::from(side);
                                let mut path = crate::drawing::BezPath::new();
                                path.move_to((side * 0.1, side * 0.3));
                                path.line_to((side * 0.5, side * 0.7));
                                path.line_to((side * 0.9, side * 0.3));
                                let mut drawing = crate::drawing::Drawing::default();
                                drawing.stroke(path, Color::Muted, 1.5);
                                cx.draw(drawing);
                            });
                    })
                    .response
                    .clicked()
            };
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
            } else if let Some(next) = move_highlight(
                entry.highlight,
                input.navigation(),
                matches.len(),
                entry.open,
            ) {
                entry.open = true;
                entry.highlight = Some(next);
            }
            entry.highlight = entry
                .highlight
                .zip(matches.len().checked_sub(1))
                .map(|(i, last)| i.min(last));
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
            rebuild |= before_expanded != visible || was_open != entry.open;
            if rebuild {
                cx.request_rebuild();
            }
            entry.revision = buffer.value_revision();
            state.commit(entry);
            result
        })
        .inner
}
