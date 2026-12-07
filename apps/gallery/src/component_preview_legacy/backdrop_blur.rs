//! Compare a uniform backdrop blur with a progressive scroll-edge blur.
//! @family Materials

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width(248.).height(150.).position(Position::Relative).clip(true).radius(12.).background(Color::Panel)
    + |cx|
    {
        for index in 0..7u64 {
            cx.keyed(index, |cx| {
                let color = if index.is_multiple_of(2) { Color::Accent } else { Color::Surface };
                column(cx).absolute(index as f32 * 36., 0.).width(36.).height(150.).background(color).end();
            });
        }
        backdrop_blur(cx, BackdropBlur::default()).absolute(20., 20.).width(90.).height(110.).radius(8.);
        scroll_edge(cx, ScrollEdgeSide::Top, BackdropBlur::default()).absolute(138., 20.).width(90.).height(110.)
            .radius(8.);
    };
}
