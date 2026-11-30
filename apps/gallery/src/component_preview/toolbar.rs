//! Group actions with an expanding spacer.
//! @family Navigation

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| "None");
    toolbar(cx).width_percent(100.).max_width(px(420.)) + |cx| {
        if button(cx).text("New").clicked() {
            state.set("New");
        }
        if button(cx).text("Open").clicked() {
            state.set("Open");
        }
        toolbar_spacer(cx);
        text(cx, state.get()).color(Color::Muted);
    };
}
