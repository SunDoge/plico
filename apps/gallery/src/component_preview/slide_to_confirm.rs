//! Drag the glass thumb to the far end to confirm the action.
//! @family Materials

use plico::{prelude::*, widgets::liquid};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| false);
    column(cx).gap(12).align(Align::Center) + |cx| {
        if liquid::slide_to_confirm(cx, "Slide to confirm", liquid::ActionState::Idle, 246.) {
            state.set(true);
        }
        if state.get() {
            text(cx, "Confirmed");
        }
    };
}
