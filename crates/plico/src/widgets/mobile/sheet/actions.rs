//! Cupertino and Material choices from MyGO ui/mobile/sheet.go (MIT, 2b2ff53d).
use super::{Look, SheetOptions, sheet};
use crate::prelude::*;

pub struct SheetAction<'a> {
    pub label: &'a str,
    pub destructive: bool,
    pub disabled: bool,
}

#[derive(Clone, Copy, Default)]
pub struct ActionSheetOptions<'a> {
    pub look: Look,
    pub title: &'a str,
    pub message: &'a str,
    pub cancel: &'a str,
    pub bottom_inset: f32,
}

/// Returns the activated action's index once. Cancellation closes the sheet.
#[component]
pub fn action_sheet(
    cx: &mut UiContext,
    open: &mut bool,
    actions: &[SheetAction<'_>],
    options: ActionSheetOptions<'_>,
) -> Option<usize> {
    let apple = options.look.resolve(cx) == Look::Cupertino;
    let header = !options.title.is_empty() || !options.message.is_empty();
    let height = if apple {
        57. * (actions.len() + 1) as f32 + 40. + if header { 72. } else { 0. }
    } else {
        52. * actions.len() as f32 + 48. + if options.title.is_empty() { 0. } else { 48. }
    } + options.bottom_inset.max(0.);
    let detent = (height / cx.viewport_size()[1].max(1.)).min(0.9);
    let sheet_options = SheetOptions {
        look: options.look,
        detents: &[detent],
        no_grabber: apple,
        bottom_inset: options.bottom_inset,
        background: apple.then_some(Color::rgba(0, 0, 0, 0)),
        ..Default::default()
    };
    let mut choice = None;
    sheet(cx, open, options.title, sheet_options, |cx| {
        if apple {
            column(cx)
                .padding_x(8)
                .padding_bottom(8)
                .gap(8)
                .grow(1.)
                .justify(Justify::End)
                .children(|cx| {
                    column(cx)
                        .background(Color::Panel)
                        .radius(14.)
                        .clip(true)
                        .children(|cx| {
                            if header {
                                column(cx)
                                    .padding_y(14)
                                    .padding_x(16)
                                    .align(Align::Center)
                                    .gap(2)
                                    .children(|cx| {
                                        if !options.title.is_empty() {
                                            text(cx, options.title)
                                                .font_size(13)
                                                .weight(700)
                                                .color(Color::Muted);
                                        }
                                        if !options.message.is_empty() {
                                            text(cx, options.message)
                                                .font_size(13)
                                                .color(Color::Muted)
                                                .text_align(Align::Center);
                                        }
                                    });
                                divider(cx);
                            }
                            action_rows(cx, actions, options.look, &mut choice);
                        });
                    let cancel = if options.cancel.is_empty() {
                        "Cancel"
                    } else {
                        options.cancel
                    };
                    if button_base(cx, cancel)
                        .height(57.)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .background(Color::Panel)
                        .pressed_background(Color::ControlPressed)
                        .radius(14.)
                        .children(|cx| {
                            text(cx, cancel)
                                .weight(700)
                                .color(Color::Accent)
                                .font_size(20);
                        })
                        .clicked()
                    {
                        cx.close_modal();
                    }
                });
        } else {
            column(cx).grow(1.).children(|cx| {
                if !options.title.is_empty() {
                    text(cx, options.title)
                        .color(Color::Muted)
                        .padding_y(12)
                        .padding_x(24);
                }
                action_rows(cx, actions, options.look, &mut choice);
            });
        }
    });
    choice
}

#[component]
fn action_rows(
    cx: &mut UiContext,
    actions: &[SheetAction<'_>],
    look: Look,
    choice: &mut Option<usize>,
) {
    let apple = look.resolve(cx) == Look::Cupertino;
    for (i, action) in actions.iter().enumerate() {
        cx.keyed(i as u64, |cx| {
            if apple && i > 0 {
                divider(cx);
            }
            let color = if action.destructive {
                Color::Danger
            } else if apple {
                Color::Accent
            } else {
                Color::Foreground
            };
            let row = button_base(cx, action.label)
                .height(if apple { 57. } else { 52. })
                .align(Align::Center)
                .justify(if apple {
                    Justify::Center
                } else {
                    Justify::Start
                })
                .padding_x(24)
                .disabled(action.disabled);
            let row = if apple {
                row.pressed_background(Color::ControlPressed)
            } else {
                row.clip(true)
            };
            if row
                .children(|cx| {
                    text(cx, action.label)
                        .color(color)
                        .font_size(if apple { 20 } else { 16 });
                    if !apple {
                        super::super::ink(cx);
                    }
                })
                .clicked()
            {
                *choice = Some(i);
                cx.close_modal();
            }
        });
    }
}
