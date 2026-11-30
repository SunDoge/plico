use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let active = cx.state(|| 0usize);
    let mut page = active.get();
    column(cx).width(250).gap(14) + |cx| {
        tabs(cx, &mut page, &["Overview", "Activity"]);
        text(cx, ["Project overview", "Recent changes"][page]).color(Color::Muted);
    };
    active.set(page);
}
