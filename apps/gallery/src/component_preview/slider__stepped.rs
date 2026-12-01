//! Snap to a tick in increments of 20 percent.
//! @name Stepped

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let value = cx.state(|| 40.);
    let mut percent = value.get();
    column(cx).width(220).gap(10) + |cx| {
        text!(cx, "Volume: {percent:.0}%");
        step_slider(cx, "Volume", &mut percent, 0.0..=100.0, 20.).width(220);
    };
    value.set(percent);
}
