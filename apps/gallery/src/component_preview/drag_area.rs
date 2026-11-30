//! Drag inside a bounded area to move the marker.
//! @family Controls

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| (0., 0.));
    let (mut x, mut y): (f64, f64) = state.get();
    column(cx).width(216.).height(126.).position(Position::Relative).radius(10.).background(Color::Panel) + |cx| {
        let (old_x, old_y) = (x, y);
        drag_area_content(
            cx,
            "Move marker",
            |cx| {
                column(cx).width(216.).height(126.).position(Position::Relative) + |cx| {
                    column(cx).absolute((97. + old_x) as f32, (52. + old_y) as f32).width(22.).height(22.)
                        .radius(11.).background(Color::Accent).end();
                };
            },
            &mut |dx, dy| {
                x = (old_x + dx).clamp(-78., 78.);
                y = (old_y + dy).clamp(-40., 40.);
            },
        );
    };
    state.set((x, y));
}
