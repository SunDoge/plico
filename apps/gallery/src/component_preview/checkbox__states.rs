//! Compare unchecked, checked, mixed, and disabled checkboxes.
//! @name States

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, true, CheckState::Mixed),
        |(off, on, mixed), ui| {
            column().gap(10.).show(ui, |ui| {
                checkbox("Select project", off).show(ui);
                checkbox("Include logs", on).show(ui);
                checkbox("Select all files", mixed).show(ui);
                checkbox("Required", &mut true).disabled(true).show(ui);
            });
        },
    );
}
