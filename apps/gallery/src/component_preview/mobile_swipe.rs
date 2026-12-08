//! Swipe across a message to reveal its mail actions.
//! @family Navigation

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{
    SwipeAction, SwipeOptions, SwipeSelection, SwipeState, swipe_row,
};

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
    let leading = [SwipeAction {
        label: "Pin",
        ..Default::default()
    }];
    let trailing = [
        SwipeAction {
            label: "Archive",
            ..Default::default()
        },
        SwipeAction {
            label: "Delete",
            destructive: true,
            ..Default::default()
        },
    ];
    ui.local(State::default, |state, ui| {
        column().width_percent(100.).gap(12.).show(ui, |ui| {
            if button("Close actions").show(ui).clicked() {
                state.swipe.close();
            }
            let selected = swipe_row(
                ui,
                Some(&mut state.swipe),
                SwipeOptions {
                    leading: &leading,
                    trailing: &trailing,
                },
                |ui| {
                    row().justify(Justify::Center).width_percent(100.).padding(14.).show(ui, |ui| {
                        text("Project notes").show(ui);
                    });
                },
            );
            if let Some(action) = selected {
                state.last = match action {
                    SwipeSelection::Leading(i) => leading[i].label,
                    SwipeSelection::Trailing(i) => trailing[i].label,
                };
            }
            text_fmt(format_args!("Action: {}", state.last)).show(ui);
        });
    });
}
