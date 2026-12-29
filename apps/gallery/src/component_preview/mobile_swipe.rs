//! Swipe across a message to reveal its mail actions.
//! @family Navigation

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{SwipeState, swipe_row};

use super::support::inbox::{MAIL_ACTIONS, action_label};

struct State {
    swipe: SwipeState,
    last: &'static str,
}

impl Default for State {
    fn default() -> Self {
        Self {
            swipe: SwipeState::default(),
            last: "None",
        }
    }
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().width_full().gap(12.).show(ui, |ui| {
            button("Close actions").on_click(|| state.swipe.close()).show(ui);
            let selected = swipe_row(ui, Some(&mut state.swipe), MAIL_ACTIONS, |ui| {
                row().justify(Justify::Center).width_full().padding(14.).child(text("Project notes")).show(ui);
            });
            if let Some(action) = selected {
                state.last = action_label(action);
            }
            fmt!("Action: {}", state.last).show(ui);
        });
    });
}
