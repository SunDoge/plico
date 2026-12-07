//! Activate an inline text action.
//! @family Navigation

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |open, ui| {
            column().gap(10.).align(Align::Center).show(ui, |ui| {
                if link(ui, "Show project details") {
                    *open = !*open;
                    ui.request_rebuild();
                }
                if *open {
                    text("A reusable Rust GUI framework.").show(ui);
                }
            });
        },
    );
}
