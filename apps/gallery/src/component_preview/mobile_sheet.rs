//! A draggable bottom sheet with medium and large detents.
//! @family Overlays
use plico::{
    prelude::*,
    widgets::mobile::{SheetOptions, sheet},
};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| false);
    let locked = cx.state(|| false);
    let mut no_dismiss = locked.get();
    switch(cx, "Require confirmation", &mut no_dismiss);
    locked.set(no_dismiss);
    let mut open = state.get();
    if button(cx).text("Open filters").clicked() {
        open = true;
    }
    sheet(
        cx,
        &mut open,
        "Filters",
        SheetOptions {
            detents: &[0.5, 0.92],
            no_dismiss,
            ..Default::default()
        },
        |cx| {
            column(cx).padding_x(16).gap(12).children(|cx| {
                text(cx, "Filters").aria_heading(1);
                if button(cx).text("Apply filters").clicked() {
                    cx.close_modal();
                }
            });
        },
    );
    state.set(open);
}
