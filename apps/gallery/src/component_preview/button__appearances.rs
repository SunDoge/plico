//! Compare standard, primary, and ghost buttons.
//! @name Appearances

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| "None");
    column(cx).gap(14).align(Align::Center) + |cx| {
        row(cx).gap(8).wrap(true).justify(Justify::Center) + |cx| {
            if button(cx).text("Standard").clicked() {
                selected.set("Standard");
            }
            if button(cx).text("Primary").primary().clicked() {
                selected.set("Primary");
            }
            if button(cx).text("Ghost").ghost().clicked() {
                selected.set("Ghost");
            }
        };
        text!(cx, "Last pressed: {}", selected.get()).color(Color::Muted);
    };
}
