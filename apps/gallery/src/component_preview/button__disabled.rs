//! Compare disabled buttons with their active counterparts.
//! @name Disabled

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().gap(10.).align(Align::Center).show(ui, |ui| {
        row().gap(8.).wrap(true).justify(Justify::Center).show(ui, |ui| {
            button("Standard").show(ui);
            button("Primary").primary().show(ui);
            button("Ghost").ghost().show(ui);
        });
        row().gap(8.).wrap(true).justify(Justify::Center).show(ui, |ui| {
            button("Standard").disabled(true).show(ui);
            button("Primary").primary().disabled(true).show(ui);
            button("Ghost").ghost().disabled(true).show(ui);
        });
    });
}
