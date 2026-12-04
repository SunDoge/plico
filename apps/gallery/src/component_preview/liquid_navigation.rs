//! Move the glass selection lens between tabs.
//! @family Materials

use plico::{prelude::*, widgets::liquid};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| 0);
    let mut selected = state.get();
    column(cx).style(super::liquid_preview_surface(400., 14, 12, 0xe7dcdd)) + |cx| {
        liquid::tabs(cx, &mut selected, &["Today", "Week", "Month"], 70.);
        text(cx, ["Daily view", "Weekly view", "Monthly view"][selected]);
    };
    state.set(selected);
}
