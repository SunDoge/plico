//! Open sections and move between headers with the arrow keys.
//! @family Disclosure

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let general = cx.state(|| true);
    let privacy = cx.state(|| false);
    let (mut a, mut b) = (general.get(), privacy.get());
    column(cx).width(250.) + |cx| {
        accordion(cx, |cx| {
            accordion_item(cx, "General", &mut a, |cx| {
                text(cx, "Workspace settings");
            });
            accordion_item(cx, "Privacy", &mut b, |cx| {
                text(cx, "Sharing settings");
            });
        });
    };
    general.set(a);
    privacy.set(b);
}
