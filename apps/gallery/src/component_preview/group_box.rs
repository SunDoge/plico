//! Group related settings under a shared accessible heading.
//! @family Layout

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (true, false),
        |(files, folders), ui| {
            column().width(224.).show(ui, |ui| {
                plico_ui::group_box("Finder").show(ui, |ui| {
                    checkbox("Show file extensions", files).show(ui);
                    checkbox("Show hidden files", folders).show(ui);
                });
            });
        },
    );
}
