//! Increase or decrease a value one step at a time.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 3.,
        |copies, ui| {
            row().gap(12.).align(Align::Center).show(ui, |ui| {
                fmt!("{copies:.0} copies").show(ui);
                stepper(ui, "Copies", copies, 1.0..=99.0, 1.);
            });
        },
    );
}
