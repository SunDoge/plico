//! Toggle independent options in a labeled button group.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (true, false),
        |(bold, accent), ui| {
            row().group("Text style").gap(4.).show(ui, |ui| {
                toggle_button("Bold", bold).show(ui);
                toggle_button("Accent", accent).show(ui);
            });
        },
    );
}
