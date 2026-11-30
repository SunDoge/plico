//! Select an ancestor in a navigation path.
//! @family Navigation

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let crumb = cx.state(|| 2);
    let mut selected = crumb.get();
    column(cx).gap(12).align(Align::Center) + |cx| {
        breadcrumbs(cx, &["Projects", "Plico", "Examples"], &mut selected);
        text!(
            cx,
            "Selected: {}",
            ["Projects", "Plico", "Examples"][selected]
        );
    };
    crumb.set(selected);
}
