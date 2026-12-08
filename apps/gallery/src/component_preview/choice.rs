//! Select a value from a row of choice buttons.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "Stable",
        |channel, ui| {
            row().gap(6.).wrap(true).show(ui, |ui| {
                for label in ["Stable", "Beta", "Nightly"] {
                    ui.keyed(label, |ui| choice(label, channel, label).show(ui));
                }
            });
        },
    );
}
