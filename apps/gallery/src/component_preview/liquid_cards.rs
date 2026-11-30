//! Compare a regular glass card, a frosted card, and a positioned lens.
//! @family Materials

use plico::{prelude::*, widgets::liquid};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width_percent(100.).max_width(px(456.)).height(216.).padding(14).position(Position::Relative).clip(true)
        .radius(16.).gap(10).align(Align::Center).background(Color::Literal(0x676785)) + |cx|
    {
        column(cx).absolute(-25., 52.).width(218.).height(140.).radius(70.).background(Color::Literal(0xbb7893))
            .end();
        column(cx).absolute(139., 37.).width(218.).height(150.).radius(75.).background(Color::Literal(0x6f9fad))
            .end();
        lens(cx);
        liquid::card(cx) + |cx| {
            text(cx, "Regular glass").color(Color::Literal(0xffffff));
        };
        liquid::frosted_card(cx, 176., 74., 14., |cx| {
            text(cx, "Frosted glass").color(Color::Literal(0xffffff));
        });
    };
}

fn lens(cx: &mut UiContext) {
    liquid::lens(cx, 48., 110., 68., 26.).end();
}
