//! Display a label and value in a property grid.
//! @family Collections

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width(246.).gap(8.).show(ui, |ui| {
        property_field("Width", "1024 px").show(ui);
        property_field("Height", "768 px").show(ui);
        property_field("Color space", "sRGB").show(ui);
    });
}
