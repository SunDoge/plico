//! Inspect a live sample with the pointer or the arrow keys.
//! @family Charts
use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| None);
    let mut value = state.get();
    column(cx).width_percent(100.).gap(8.).children(|cx| {
        crate::charts::live(cx, &mut value);
    });
    state.set(value);
}
