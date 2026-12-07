//! Compare a regular glass card, a frosted card, and a positioned lens.
//! @family Materials

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width_full().max_width(px(456.)).height(216.).padding(14.).position(Position::Relative).clip(true)
        .radius(16.).gap(10.).align(Align::Center).background(Color::Literal(0x676785)).show(ui, |ui| {
            box_().absolute(-25., 52.).width(218.).height(140.).radius(70.).background(Color::Literal(0xbb7893))
                .show(ui);
            box_().absolute(139., 37.).width(218.).height(150.).radius(75.).background(Color::Literal(0x6f9fad))
                .show(ui);
            liquid::lens(ui, 48., 110., 68., 26.);
            liquid::card().show(ui, |ui| {
                text("Regular glass").color(Color::Literal(0xffffff)).show(ui);
            });
            liquid::frosted_card(ui, 176., 74., 14., |ui| {
                text("Frosted glass").color(Color::Literal(0xffffff)).show(ui);
            });
        });
}
