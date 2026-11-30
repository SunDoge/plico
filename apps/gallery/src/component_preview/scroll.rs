//! Scroll a column vertically or a row horizontally.
//! @family Layout

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width(246.).gap(16) + |cx| {
        scroll(cx).height(104.).background(Color::Panel) + |cx| {
            for index in 0..12u64 {
                cx.keyed(index, |cx| {
                    text!(cx, "Vertical item {}", index + 1).padding(6).shrink(0.);
                });
            }
        };
        scroll_horizontal(cx).height(36.).gap(8).background(Color::Panel) + |cx| {
            for index in 0..8u64 {
                cx.keyed(index, |cx| {
                    text!(cx, "Card {}", index + 1).width(86.).shrink(0.);
                });
            }
        };
    };
}
