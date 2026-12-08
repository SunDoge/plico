//! Activate the glass action button to switch to its success state.
//! @family Materials

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || liquid::ActionState::Idle,
        |state, ui| {
            if liquid::action_button(ui, "Deliver", *state) {
                *state = match *state {
                    liquid::ActionState::Idle => liquid::ActionState::Success,
                    _ => liquid::ActionState::Idle,
                };
                ui.request_rebuild();
            }
        },
    );
}
