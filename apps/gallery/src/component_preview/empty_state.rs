//! Present the next action when a collection is empty.
//! @family Feedback

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| false);
    if state.get() {
        text(cx, "Project created");
    } else {
        column(cx).width_percent(100.).max_width(px(350.)) + |cx| {
            if empty_state(cx, "No projects", "Start by adding a project.", Some("Add project")) {
                state.set(true);
            }
        };
    }
}
