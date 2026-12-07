//! Group a title, description, and body in a panel.
//! @family Layout

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    panel(
        ui,
        Some("Build cache"),
        Some("Shared across this workspace."),
        |ui| {
            progress(ui, "Cache used", 0.62);
        },
    );
}
