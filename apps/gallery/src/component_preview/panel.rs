//! Group a title, description, and body in a panel.
//! @family Layout

use plico_tree::prelude::*;

#[plico_tree::component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    panel()
        .title("Build cache")
        .description("Shared across this workspace.")
        .child(progress_bar("Cache used", 0.62).heading(true))
        .show(ui);
}
