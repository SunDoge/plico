//! Adjust the linear region of a symmetric logarithmic scale.
//! @family Charts
use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| 0);
    let mut value = state.get();
    column(cx).width_percent(100.).gap(8.).children(|cx| {
        crate::charts::signed(cx, &mut value);
    });
    state.set(value);
}
