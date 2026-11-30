//! Scroll and select items in a virtual grid.
//! @family Collections

use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| Some(0));
    let mut item = selected.get();
    grid_view(cx, 72, 96., 46.)
        .width(percent(100.))
        .height(180.)
        .aria_label("Projects")
        .select(&mut item)
        .cells_labeled(
            |index| index as u64,
            |index| format!("Project {}", index + 1),
            |cx, index| {
                text!(cx, "Project {}", index + 1);
            },
        );
    selected.set(item);
}
