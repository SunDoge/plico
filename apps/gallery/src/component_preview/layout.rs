//! Combine rows, columns, spacers, dividers, and a responsive grid.
//! @family Layout

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width_full().max_width(370.).gap(12.).show(ui, |ui| {
        control_row(8.).show(ui, |ui| {
            text("Workspace").weight(650).show(ui);
            spacer().show(ui);
            text("Synced").color(Color::Muted).show(ui);
        });
        divider().background(Color::Border).show(ui);
        grid().width_full().grid_columns([fr(1.), fr(1.)]).gap(8.).show(ui, |ui| {
            for title in ["Sources", "Assets", "Logs", "Notes"] {
                ui.keyed(title, |ui| {
                    column().padding(10.).radius(8.).background(Color::Panel).child(text(title)).show(ui);
                });
            }
        });
    });
}
