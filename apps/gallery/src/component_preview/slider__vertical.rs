//! Move the vertical thumb up to increase the value.
//! @name Vertical

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let value = cx.state(|| 45.);
    let mut volume = value.get();
    row(cx).gap(18).align(Align::Center) + |cx| {
        slider(cx, "Volume", &mut volume, 0.0..=100.0).vertical(true).height(144.);
        text!(cx, "{volume:.0}%");
    };
    value.set(volume);
}
