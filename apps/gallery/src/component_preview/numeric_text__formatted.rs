//! Move the delay by ten milliseconds to see unchanged digits and units stay in place.
//! @name Formatted value
use plico::{Animation, Easing, prelude::*};
use std::time::Duration;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let delay = cx.state(|| 120_u32);
    let down = cx.state(|| false);
    column(cx).align(Align::Center).gap(12).font_size(32).font_weight(700) + |cx| {
        numeric_text_with(cx, &format!("{} ms", delay.get()), down.get(),
            Animation::tween(Duration::from_millis(200), Easing::Linear));
        let mut value = f64::from(delay.get());
        if step_slider(cx, "Delay", &mut value, 0. ..=250., 10.).response().changed() {
            down.set(value < f64::from(delay.get()));
            delay.set(value as u32);
        }
    };
}
