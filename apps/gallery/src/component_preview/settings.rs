//! Organize related controls into a labeled settings section.
//! @family Layout

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| true);
    let mut enabled = state.get();
    column(cx).width_percent(100.).max_width(px(400.)) + |cx| {
        settings_section(cx, "Workspace") + |cx| {
            settings_row(cx, "Notifications") + |cx| {
                switch(cx, "Enable", &mut enabled);
            };
        };
    };
    state.set(enabled);
}
