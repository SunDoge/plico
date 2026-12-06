//! Compare disabled buttons with their active counterparts.
//! @name Disabled

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).gap(10).align(Align::Center) + |cx| {
        row(cx).gap(8).wrap(true).justify(Justify::Center) + |cx| {
            button(cx).text("Standard");
            button(cx).text("Primary").primary();
            button(cx).text("Ghost").ghost();
        };
        row(cx).gap(8).wrap(true).justify(Justify::Center) + |cx| {
            button(cx).text("Standard").disabled(true);
            button(cx).text("Primary").primary().disabled(true);
            button(cx).text("Ghost").ghost().disabled(true);
        };
    };
}
