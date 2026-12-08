//! Group a title, description, and body in a panel.
//! @family Layout

use plico_tree::prelude::*;

#[plico_tree::component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    panel(
        Some("Build cache"),
        Some("Shared across this workspace."),
        |ui| {
            progress(ui, "Cache used", 0.62);
        },
    )
    .show(ui);
}
