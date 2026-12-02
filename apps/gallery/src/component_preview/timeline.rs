//! Scrub, pause and reverse the card, title and staggered rows on one playhead.
//! @family Motion
use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    let controls = cx.state(|| (0_u64, false, false));
    let (mut run, mut paused, mut reverse) = controls.get();
    column(cx)
        .width_percent(100.)
        .max_width(520.)
        .padding(24)
        .background(Color::Panel)
        .children(|cx| crate::timeline_intro::intro(cx, &mut run, &mut paused, &mut reverse));
    controls.set((run, paused, reverse));
}
