//! Interact with an embedded browser document positioned by the Plico layout.
//! @family Content

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width_percent(100.).max_width(px(370.)).gap(10) + |cx| {
        text(cx, "Embedded document").weight(650);
        document(cx);
    };
}

fn document(cx: &mut UiContext) {
    let key = plico::EmbeddedViewKey::from_parts(1, 1).expect("demo view key");
    web_view(cx, key)
        .width_percent(100.)
        .height(132.)
        .radius(8.)
        .background(Color::Panel)
        .border(1., Color::Border)
        .end();
}
