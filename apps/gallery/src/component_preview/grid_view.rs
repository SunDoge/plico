//! Scroll and select items in a virtual grid.
//! @family Collections

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(Some(0usize), |selected, ui| {
        virtual_grid_view(
            0..72,
            |index| index,
            |index| format!("Project {}", index + 1),
        ).cell_size(96., 46.).height(180.).aria_label("Projects").select(selected).show(ui, |ui, index| {
            fmt!("Project {}", index + 1).semantic_hidden().show(ui);
        });
    });
}
