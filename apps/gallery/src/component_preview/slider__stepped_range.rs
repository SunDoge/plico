//! Select a price range in ten-unit steps.
//! @name Stepped range

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let range = cx.state(|| (50., 50.));
    let (mut low, mut high) = range.get();
    column(cx).width(220).gap(10) + |cx| {
        text!(cx, "${low:.0} to ${high:.0}");
        range_slider(cx, "Price", &mut low, &mut high, 0.0..=100.0).step(10.).width(220);
    };
    range.set((low, high));
}
