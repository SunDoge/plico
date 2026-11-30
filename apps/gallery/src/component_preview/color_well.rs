use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| Color::Literal(0x7455ab));
    let is_open = cx.state(|| false);
    let (mut color, mut open) = (selected.get(), is_open.get());
    column(cx).height(350.) + |cx| {
        color_well(cx, "Accent color", &mut color, &mut open);
    };
    selected.set(color);
    is_open.set(open);
}
