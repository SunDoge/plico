//! Allocate the same space to short and long segment labels.
//! @name Equal width

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let selected = cx.state(|| 0);
    let mut index = selected.get();
    column(cx).width_percent(100.).max_width(px(340.)) + |cx| {
        segmented_control(cx, &mut index, &["Day", "Full work week", "Month"]).label("Time range").fill_equally()
            .changed();
    };
    selected.set(index);
}
