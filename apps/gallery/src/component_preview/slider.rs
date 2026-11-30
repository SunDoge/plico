use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let volume = cx.state(|| 40.0);
    let mut value = volume.get();
    column(cx).width(220).gap(10).children(|cx| {
        text!(cx, "Volume: {:.0}%", value);
        slider(cx, "Volume", &mut value, 0.0..=100.0).width(220);
    });
    volume.set(value);
}
