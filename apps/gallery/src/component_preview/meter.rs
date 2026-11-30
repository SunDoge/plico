//! Compare a measurement against warning and critical levels.
//! @family Feedback

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| 76.);
    let mut usage = state.get();
    column(cx).width(216.).gap(16) + |cx| {
        meter(
            cx,
            "Disk usage",
            usage,
            0.0..=100.0,
            MeterLevels {
                warning: Some(80.),
                critical: Some(95.),
            },
        );
        slider(cx, "Adjust usage", &mut usage, 0.0..=100.0);
    };
    state.set(usage);
}
