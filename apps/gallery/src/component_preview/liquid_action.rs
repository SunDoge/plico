//! Activate the glass action button to switch to its success state.
//! @family Materials

use plico::{prelude::*, widgets::liquid};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| liquid::ActionState::Idle);
    if liquid::action_button(cx, "Deliver", state.get()) {
        state.set(match state.get() {
            liquid::ActionState::Idle => liquid::ActionState::Success,
            _ => liquid::ActionState::Idle,
        });
    }
}
