//! Roll the changed digits upwards or downwards as the counter changes.
//! @family Motion
use plico::{
    Animation,
    drawing::{BezPath, Drawing},
    prelude::*,
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let counter = cx.state(|| 0_i64);
    let direction = cx.state(|| false);
    let checked = cx.state(|| false);
    row(cx).gap(16).align(Align::Center) + |cx| {
        if button(cx).text("−").aria_label("Decrease").clicked() {
            counter.update(|n| *n = n.saturating_sub(1));
            direction.set(true);
        }
        column(cx).width(80.).font_size(32).font_weight(700).align(Align::Center) + |cx| {
            numeric_text(cx, &counter.get().to_string(), direction.get());
        };
        if button(cx).text("+").aria_label("Increase").clicked() {
            counter.update(|n| *n = n.saturating_add(1));
            direction.set(false);
        }
        let mut done = checked.get();
        checkbox_base(cx, "Task completed", &mut done).width(36.).height(36.).children(|cx, response| {
            let drawn = cx.animate_to("drawn", if response.checked() { 1. } else { 0. }, Animation::SMOOTH);
            column(cx).width(36.).height(36.).radius(8.).border(2., Color::Border) + |cx| {
                let mut path = BezPath::new();
                // Drawing coordinates start at the content box, inside the 2 px border.
                path.move_to((7., 17.));
                path.line_to((13., 23.));
                path.line_to((25., 9.));
                let mut drawing = Drawing::default();
                drawing.stroke_trimmed(&path, 0. ..f64::from(drawn), Color::Accent, 3.);
                cx.draw(drawing);
            };
        });
        checked.set(done);
    };
    row(cx).gap(10).padding_top(10) + |cx| {
        for (id, color) in [0x2563eb, 0x16a34a, 0xd97706, 0xdb2777].into_iter().enumerate()
        {
            column(cx).key(id).width(56.).height(40.) + |cx| {
                let amount = cx.animate_to("lift", if cx.hovered_within() { 1. } else { 0. },
                    Animation::SNAPPY);
                let scale = 1. + 0.06 * amount;
                column(cx).width(56.).height(40.).radius(8.).background(Color::Literal(color))
                    .translate(0., -6. * amount).scale(scale, scale) + |_cx|
                {};
            };
        }
    };
}
