//! Toggle independent options in a labeled button group.
//! @family Controls

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(|| (true, false));
    let (mut bold, mut accent) = source.get();
    toggle_group(cx, "Text style") + |cx| {
        toggle_button(cx, "Bold", &mut bold).response();
        toggle_button(cx, "Accent", &mut accent).response();
    };
    source.set((bold, accent));
}
