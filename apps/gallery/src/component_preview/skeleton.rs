//! Show a shimmer while content loads.
//! @family Feedback

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).gap(10) + |cx| {
        skeleton(cx, 135., 20., true);
        skeleton(cx, 220., 12., true);
        skeleton(cx, 184., 12., true);
    };
}
