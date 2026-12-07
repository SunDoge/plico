//! Inspect the retained elements in a small editable view.
//! @family Tools
//! @tall

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width_percent(100.).height_percent(100.) + |cx| {
        plico::widgets::inspector(cx, true, |cx| {
            column(cx).gap(12).padding(8) + |cx| {
                text(cx, "Sample content");
                button(cx).text("Action");
            };
        });
    };
}
