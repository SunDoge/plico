//! Edit a decimal amount with a defined step.
//! @family Controls

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| "12.50".to_owned());
    let mut value = state.get();
    decimal_input(cx, "Amount", &mut value, "0", "", "0.01");
    state.set(value);
}
