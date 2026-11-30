//! Adjust the two endpoints of a numeric range.
//! @family Controls

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| (20., 75.));
    let (mut low, mut high) = state.get();
    column(cx).width(240.).gap(12) + |cx| {
        range_slider(cx, "Price", &mut low, &mut high, 0.0..=100.0);
        text!(cx, "${low:.0} to ${high:.0}");
    };
    state.set((low, high));
}
