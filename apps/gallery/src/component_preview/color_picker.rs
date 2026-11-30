//! Adjust hue, saturation, brightness, and opacity.
//! @family Controls
//! @tall

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| Color::Literal(0x7455ab));
    let mut color = state.get();
    column(cx).width(248.).gap(8) + |cx| {
        color_picker(cx, &mut color);
    };
    state.set(color);
}
