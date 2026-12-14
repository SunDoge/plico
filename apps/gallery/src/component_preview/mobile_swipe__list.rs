//! Reveal actions on a message while scrolling the inbox.
//! @name Scrollable inbox

use plico::Direction;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::swipe_row;

use super::support::inbox::{MAIL_ACTIONS, action_label};

#[derive(Default)]
struct State {
    rtl: bool,
    result: Option<(usize, &'static str)>,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().width_percent(100.).gap(8.).show(ui, |ui| {
            checkbox("Right-to-left layout", &mut state.rtl).show(ui);
            let dir = if state.rtl { Direction::Rtl } else { Direction::Ltr };
            ui.provide(dir, |ui| {
                scroll().width_percent(100.).height(164.).show(ui, |ui| {
                    column().width_percent(100.).show(ui, |ui| {
                        for i in 1..=12usize {
                            ui.keyed(i, |ui| {
                                column().width_percent(100.).height(48.).shrink(0.).show(
                                    ui,
                                    |ui| {
                                        let selection = swipe_row(ui, None, MAIL_ACTIONS, |ui| {
                                            if button(format!("Message {i}")).height(48.).width_percent(100.).show(ui)
                                                .clicked()
                                            {
                                                state.result = Some((i, "Open"));
                                            }
                                        });
                                        if let Some(selection) = selection {
                                            state.result = Some((i, action_label(selection)));
                                        }
                                    },
                                );
                            });
                        }
                    });
                });
            });
            if let Some((i, action)) = state.result {
                text_fmt(format_args!("{action} message {i}")).show(ui);
            }
        });
    });
}
