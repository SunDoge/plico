//! Select a month or shuffle the animated sales bars.
//! @family Charts
use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(crate::charts::Charts::default);
    let mut value = state.get();
    column(cx).width_percent(100.).gap(8.).children(|cx| {
        crate::charts::sales(cx, &mut value);
    });
    state.set(value);
}
