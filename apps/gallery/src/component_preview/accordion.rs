//! Open sections and move between headers with the arrow keys.
//! @family Disclosure

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value((true, false), |(general, privacy), ui| {
        column().width(250.).show(ui, |ui| {
            accordion().show(ui, |ui| {
                accordion_item("General", general).child(text("Workspace settings")).show(ui);
                accordion_item("Privacy", privacy).child(text("Sharing settings")).show(ui);
            });
        });
    });
}
