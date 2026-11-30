use crate::prelude::*;

#[derive(Default, Clone, PartialEq)]
pub(in crate::widgets) struct SuggestionList {
    popup: PopoverState,
    pointer: Option<(f64, f64)>,
}

pub(super) struct Rows<'a, 'v> {
    pub matches: &'a [&'a SelectOption<'v, ()>],
    pub highlight: Option<usize>,
    pub submit: bool,
    pub panel: Option<crate::Style>,
    pub empty_message: Option<&'a str>,
}

impl SuggestionList {
    pub(in crate::widgets) fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    pub(in crate::widgets) fn show<'a>(
        &mut self,
        cx: &mut UiContext<'_>,
        anchor: u64,
        width: f32,
        matches: &[&SelectOption<'a, ()>],
        highlight: Option<usize>,
        submit: bool,
    ) -> (Option<&'a str>, Option<usize>) {
        self.show_rows(
            cx,
            anchor,
            width,
            Rows {
                matches,
                highlight,
                submit,
                panel: None,
                empty_message: None,
            },
            |item, label, on, size| {
                let item = item
                    .min_height(0.)
                    .align(Align::Center)
                    .padding_x(f32::from(size.spacing) * 2.5)
                    .padding_y(f32::from(size.spacing) * 1.5)
                    .radius(f32::from(size.radius));
                let item = if on {
                    item.background(Color::Accent)
                } else {
                    item
                };
                item.children(|cx| {
                    text(cx, label)
                        .color(if on {
                            Color::OnAccent
                        } else {
                            Color::Foreground
                        })
                        .ellipsis(true);
                })
                .response
            },
        )
    }

    pub(super) fn show_rows<'a>(
        &mut self,
        cx: &mut UiContext<'_>,
        anchor: u64,
        width: f32,
        rows: Rows<'_, 'a>,
        mut face: impl FnMut(crate::ButtonBase<'_, '_, '_>, &str, bool, crate::Metrics) -> Response,
    ) -> (Option<&'a str>, Option<usize>) {
        let Rows {
            matches,
            highlight,
            submit,
            panel,
            empty_message,
        } = rows;
        let previously_open = self.is_open();
        let visible = !matches.is_empty() || empty_message.is_some();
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
        let moved = previously_open && pointer != self.pointer;
        self.pointer = pointer;
        let highlighted = highlight;
        let mut pointed = None;
        let size = cx.theme().metrics;
        let popup = cx.input_suggestions(&mut self.popup, anchor, width);
        let rows = |cx: &mut UiContext<'_>| {
            if let Some(message) = empty_message {
                text(cx, message);
            }
            for (index, option) in matches.iter().enumerate() {
                let on = highlighted == Some(index);
                let item = button_base(cx, option.label)
                    .key(option.key)
                    .semantic_role(crate::WidgetRole::Option)
                    .selected(on)
                    .tab_stop(false)
                    .keep_pointer_focus()
                    .width_percent(100.)
                    .shrink(0.);
                let response = face(item, option.label, on, size);
                if response.clicked() {
                    picked = Some(option.label);
                }
                if moved && response.hovered() {
                    pointed = Some(index);
                }
            }
        };
        if let Some(style) = panel {
            popup.bare().panel_style(style).children(rows);
        } else {
            popup.children(rows);
        }
        (picked, pointed)
    }
}

/// Opening the suggestion session does not require a visible option row.
pub(in crate::widgets) fn opens_suggestions(input: crate::InputResponse) -> bool {
    input.clicked
        || matches!(
            input.navigation(),
            Some(InputNavigation::Next | InputNavigation::Previous)
        )
}

pub(in crate::widgets) fn clamp_highlight(highlight: Option<usize>, count: usize) -> Option<usize> {
    highlight
        .zip(count.checked_sub(1))
        .map(|(index, last)| index.min(last))
}

pub(in crate::widgets) fn move_highlight(
    highlighted: Option<usize>,
    navigation: Option<InputNavigation>,
    count: usize,
    was_open: bool,
) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match navigation {
        Some(InputNavigation::Next) => Some(highlighted.map_or(0, |index| (index + 1).min(last))),
        Some(InputNavigation::Previous) => Some(
            highlighted.map_or(if was_open { 0 } else { last }, |index| {
                index.saturating_sub(1).min(last)
            }),
        ),
        _ => None,
    }
}
