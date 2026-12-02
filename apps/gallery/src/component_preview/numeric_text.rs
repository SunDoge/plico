//! Roll the changed digits upwards or downwards as the counter changes.
//! @family Motion
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let counter = cx.state(|| 0_i64);
    let direction = cx.state(|| false);
    row(cx).gap(16).align(Align::Center) + |cx| {
        if button(cx).text("−").aria_label("Decrease").clicked() {
            counter.update(|n| *n = n.saturating_sub(1));
            direction.set(true);
        }
        column(cx).width(80.).font_size(32).font_weight(700).align(Align::Center) + |cx| {
            numeric_text(cx, &counter.get().to_string(), direction.get());
        };
        if button(cx).text("+").aria_label("Increase").clicked() {
            counter.update(|n| *n = n.saturating_add(1));
            direction.set(false);
        }
    };
}
