//! Drag or use the arrow keys to resize adjacent panes.
//! @family Layout

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| 110.);
    let mut width = state.get();
    column(cx).width_percent(100.).max_width(px(480.)) + |cx| {
        split_pane(cx, &mut width).reset(110.).panes(
            |cx| {
                column(cx).height(125.).padding(10).background(Color::Panel) + |cx| {
                    text(cx, "Files");
                };
            },
            |cx| {
                column(cx).height(125.).padding(10) + |cx| {
                    text(cx, "Editor");
                };
            },
        );
    };
    state.set(width);
}
