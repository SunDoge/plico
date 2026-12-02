//! Slide a navigation panel in from either edge.
//! @family Navigation
use plico::{
    prelude::*,
    widgets::mobile::{DrawerOptions, drawer},
};

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| false);
    let end = cx.state(|| false);
    let mut side = end.get();
    switch(cx, "Right edge", &mut side);
    end.set(side);
    let mut open = state.get();
    if button(cx).text("Open drawer").clicked() {
        open = true;
    }
    drawer(
        cx,
        &mut open,
        "Navigation",
        DrawerOptions {
            end: side,
            ..Default::default()
        },
        |cx| {
            if button(cx).text("Done").clicked() {
                cx.close_modal();
            }
        },
    );
    state.set(open);
}
