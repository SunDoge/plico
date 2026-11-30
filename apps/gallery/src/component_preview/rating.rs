//! Choose a star rating.
//! @family Controls

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| 3);
    let mut stars = state.get();
    column(cx).gap(10).align(Align::Center) + |cx| {
        rating(cx, &mut stars, 5);
        text!(cx, "{stars} of 5");
    };
    state.set(stars);
}
