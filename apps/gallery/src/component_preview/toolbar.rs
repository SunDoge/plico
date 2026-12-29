//! Group actions with an expanding spacer.
//! @family Navigation

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value("None", |status, ui| {
        toolbar().max_width(420.).show(ui, |ui| {
            button("New").on_click(|| *status = "New").show(ui);
            button("Open").on_click(|| *status = "Open").show(ui);
            spacer().show(ui);
            text(*status).color(Color::Muted).show(ui);
        });
    });
}
