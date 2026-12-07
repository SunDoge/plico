//! Select a value from a row of choice buttons.
//! @family Controls

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| "Stable");
    let mut channel = state.get();
    row(cx).gap(6).wrap(true) + |cx| {
        for label in ["Stable", "Beta", "Nightly"] {
            cx.keyed(label, |cx| {
                choice(cx, label, &mut channel, label);
            });
        }
    };
    state.set(channel);
}
