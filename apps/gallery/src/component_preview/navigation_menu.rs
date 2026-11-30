//! Select a destination in a navigation list.
//! @family Navigation

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(|| "Overview");
    let selected = source.get();
    column(cx).width(224.).gap(6) + |cx| {
        for name in ["Overview", "Tasks", "Settings"] {
            cx.keyed(name, |cx| {
                if (nav_entry(cx, name, selected == name) + |cx| {
                    text(cx, name);
                }).response.clicked()
                {
                    source.set(name);
                }
            });
        }
    };
}
