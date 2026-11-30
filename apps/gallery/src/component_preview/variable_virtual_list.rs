//! Scroll through mixed-height rows measured as they become visible.
//! @family Collections

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    variable_virtual_list(cx, 500, 48.).width(244.).height(172.).rows(
        |index| index as u64,
        |cx, index| {
            column(cx).width_percent(100.).padding(8).gap(4) + |cx| {
                text!(cx, "Build {}", index + 1);
                if index.is_multiple_of(3) {
                    text(cx, "Awaiting a worker").color(Color::Muted);
                }
            };
        },
    );
}
