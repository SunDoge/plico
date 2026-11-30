//! Compare glass button shapes and grouped actions over a painted backdrop.
//! @family Materials

use plico::{prelude::*, widgets::liquid};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width_percent(100.).max_width(px(400.)).padding(14).gap(8).align(Align::Center).radius(14.)
        .background(Color::Literal(0x7f849e)) + |cx|
    {
        liquid::clear_button(cx, "Play", &crate::icons::PLAY);
        liquid::button(cx, "Continue");
        liquid::button_group(cx, false) + |cx| {
            liquid::group_item(cx, "Back");
            liquid::group_separator(cx, false);
            liquid::group_item(cx, "Next");
        };
        liquid::badge(cx, "Ready", 85.);
    };
}
