//! Increase or decrease a value one step at a time.
//! @family Controls

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| 3.);
    let mut copies = state.get();
    row(cx).gap(12).align(Align::Center) + |cx| {
        text!(cx, "{copies:.0} copies");
        stepper_labeled(cx, "Copies", &mut copies, 1.0..=99.0, 1.);
    };
    state.set(copies);
}
