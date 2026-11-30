//! Group a title, description, and body in a panel.
//! @family Layout

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    panel(cx, "Build cache").description("Shared across this workspace.") + |cx| {
        progress(cx, "Cache used", 0.62);
    };
}
