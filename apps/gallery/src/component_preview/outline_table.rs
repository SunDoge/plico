//! Show multiple columns in a virtualized hierarchy.
//! @family Collections

use plico_tree::prelude::*;

use super::support::file_tree::{ROOTS, children, label, state};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(state, |state, ui| {
        let columns = [
            TableColumnSpec::new("File").width(160.),
            TableColumnSpec::new("Type").width(72.),
        ];
        column().width_full().max_width(px(270.)).show(ui, |ui| {
            outline(ROOTS, children, label).height(168.).aria_label("Project files").generation(1)
                .show_cells(ui, state, &columns, |ui, id, column| {
                text(if column == 0 {
                    label(id)
                } else if *id == 1 { "Folder" } else { "File" }).show(ui);
            });
        });
    });
}
