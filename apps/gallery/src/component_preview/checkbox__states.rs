//! Compare unchecked, checked, mixed, and disabled checkboxes.
//! @name States

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let choices = cx.state(|| (false, true, CheckState::Mixed));
    let (mut off, mut on, mut mixed) = choices.get();
    let mut locked = true;
    column(cx).gap(10) + |cx| {
        checkbox(cx, "Select project", &mut off);
        checkbox(cx, "Include logs", &mut on);
        checkbox_state(cx, "Select all files", &mut mixed);
        checkbox(cx, "Required", &mut locked).disabled(true);
    };
    choices.set((off, on, mixed));
}
