//! Compare glass button shapes and grouped actions over a painted backdrop.
//! @family Materials

use plico::{prelude::*, widgets::liquid};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).style(super::liquid_preview_surface(400., 14, 8, 0x7f849e)) + |cx| {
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
