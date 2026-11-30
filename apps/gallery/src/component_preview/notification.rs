//! Dismiss and restore a notification inline.
//! @family Feedback

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| true);
    let mut visible = state.get();
    column(cx).width_percent(100.).max_width(px(390.)).gap(8) + |cx| {
        notification(cx, "Changes saved", &mut visible, Tone::Success);
        if !visible && button(cx).text("Show notification").clicked() {
            visible = true;
        }
    };
    state.set(visible);
}
