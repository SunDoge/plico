//! Compare the same latency samples on linear and logarithmic axes.
//! @family Charts
use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| true);
    let mut value = state.get();
    column(cx).width_percent(100.).gap(8.).children(|cx| {
        crate::charts::latency(cx, &mut value);
    });
    state.set(value);
}
