//! Compare progress with a known length to activity of unknown duration.
//! @name Activity

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let show_second = cx.state(|| false);
    let mut show = show_second.get();
    column(cx).width(220.).gap(10) + |cx| {
        text(cx, "Receiving");
        progress_bar(cx, "Receiving", -1., ProgressOptions::default());
        text(cx, "Sending");
        progress_bar(
            cx,
            "Sending",
            -1.,
            ProgressOptions {
                reverse: true,
                ..Default::default()
            },
        );
        row(cx).align(Align::Center).gap(8) + |cx| {
            spinner_with(cx, "Primary activity", 24., Color::Accent);
            if show {
                spinner_with(cx, "Secondary activity", 24., Color::Accent);
            }
        };
        checkbox(cx, "Show second spinner", &mut show);
    };
    show_second.set(show);
}
