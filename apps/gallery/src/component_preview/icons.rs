//! Display an SVG as an icon with inherited foreground color.
//! @family Content

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    row().gap(18.).align(Align::Center).show(ui, |ui| {
        icon(&crate::icons::SAVE).size(24., 24.).show(ui);
        icon(&crate::icons::SAVE).size(36., 36.).color(Color::Accent).show(ui);
    });
}
