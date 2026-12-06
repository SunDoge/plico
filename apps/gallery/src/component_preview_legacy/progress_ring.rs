//! Show measured progress in a circular indicator.
//! @family Feedback

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let value = cx.state(|| 0.65);
    let mut fraction = value.get();
    column(cx).gap(12).align(Align::Center).children(|cx| {
        progress_ring(cx, fraction as f32);
        slider(cx, "Completion", &mut fraction, 0.0..=1.0).width(200);
    });
    value.set(fraction);
}
