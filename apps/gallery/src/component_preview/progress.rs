use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let completion = cx.state(|| 0.4);
    let mut fraction = completion.get();
    column(cx).width(220).gap(12) + |cx| {
        progress(cx, "Upload", fraction as f32);
        slider(cx, "Completion", &mut fraction, 0.0..=1.0).width(220);
    };
    completion.set(fraction);
}
