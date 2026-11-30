//! Activate an inline text action.
//! @family Navigation

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| false);
    column(cx).gap(10).align(Align::Center) + |cx| {
        if link(cx, "Show project details").clicked() {
            state.set(!state.get());
        }
        if state.get() {
            text(cx, "A reusable Rust GUI framework.");
        }
    };
}
