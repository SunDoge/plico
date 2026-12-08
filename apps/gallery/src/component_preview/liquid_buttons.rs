//! Compare glass button shapes and grouped actions over a painted backdrop.
//! @family Materials

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width_full().max_width(px(400.)).padding(14.).gap(8.).align(Align::Center).radius(14.)
        .background(Color::Literal(0x7f849e)).show(ui, |ui| {
            liquid::clear_button(ui, "Play", &crate::icons::PLAY);
            liquid::button(ui, "Continue");
            liquid::button_group(false).show(ui, |ui| {
                liquid::group_item(ui, "Back");
                liquid::group_separator(ui, false);
                liquid::group_item(ui, "Next");
            });
            liquid::badge("Ready", 85.).show(ui);
        });
}
