//! Organize related controls into a labeled settings section.
//! @family Layout

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || true,
        |enabled, ui| {
            column().width_full().max_width(400.).show(ui, |ui| {
                settings_section(ui, "Workspace", None, |ui| {
                    settings_row(ui, "Notifications", None, |ui| {
                        switch("Enable", enabled).show(ui);
                    });
                });
            });
        },
    );
}
