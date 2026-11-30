//! Display an SVG as an icon with inherited foreground color.
//! @family Content

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    row(cx).gap(18).align(Align::Center) + |cx| {
        icon(cx, &crate::icons::SAVE).size(24., 24.);
        svg(cx, &crate::icons::SAVE).size(36., 36.).color(Color::Accent);
    };
}
