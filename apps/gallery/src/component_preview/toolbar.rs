//! Group actions with an expanding spacer.
//! @family Navigation

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "None",
        |status, ui| {
            toolbar().max_width(420.).show(ui, |ui| {
                if button("New").show(ui).clicked() {
                    *status = "New";
                }
                if button("Open").show(ui).clicked() {
                    *status = "Open";
                }
                spacer().show(ui);
                text(*status).color(Color::Muted).show(ui);
            });
        },
    );
}
