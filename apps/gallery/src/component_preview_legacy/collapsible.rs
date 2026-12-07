use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let expanded = cx.state(|| false);
    let mut open = expanded.get();
    column(cx).width(250) + |cx| {
        collapsible(cx, "Build details", &mut open, |cx| {
            text(cx, "9 checks passed.").color(Color::Muted);
        });
    };
    expanded.set(open);
}
