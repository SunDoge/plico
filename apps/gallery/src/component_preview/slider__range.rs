//! Adjust two thumbs to choose a price range.
//! @name Range

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let range = cx.state(|| (20., 75.));
    let (mut low, mut high) = range.get();
    column(cx).width(220).gap(10) + |cx| {
        text!(cx, "${low:.0} to ${high:.0}");
        range_slider(cx, "Price", &mut low, &mut high, 0.0..=100.0).width(220);
    };
    range.set((low, high));
}
