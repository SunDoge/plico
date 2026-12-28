//! Display an SVG as an icon with inherited foreground color.
//! @family Content

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    control_row(18.).show(ui, |ui| {
        icon(&crate::icons::SAVE).square(24.).show(ui);
        icon(&crate::icons::SAVE).square(36.).color(Color::Accent).show(ui);
    });
}
