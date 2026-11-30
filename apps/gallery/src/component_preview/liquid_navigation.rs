//! Move the glass selection lens between tabs.
//! @family Materials

use plico::{prelude::*, widgets::liquid};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| 0);
    let mut selected = state.get();
    column(cx).width_percent(100.).max_width(px(400.)).padding(14).gap(12).align(Align::Center).radius(14.)
        .background(Color::Literal(0xe7dcdd)) + |cx|
    {
        liquid::tabs(cx, &mut selected, &["Today", "Week", "Month"], 70.);
        text(cx, ["Daily view", "Weekly view", "Monthly view"][selected]);
    };
    state.set(selected);
}
