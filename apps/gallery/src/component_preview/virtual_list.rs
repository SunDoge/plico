//! Scroll through 500 fixed-height rows with only visible rows mounted.
//! @family Collections

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    virtual_list(cx, 500, 30.).width(244.).height(172.).rows(
        |index| index as u64,
        |cx, index| {
            row(cx).width_percent(100.).height_percent(100.).align(Align::Center).padding_x(8) + |cx| {
                text!(cx, "Build {}", index + 1);
            };
        },
    );
}
