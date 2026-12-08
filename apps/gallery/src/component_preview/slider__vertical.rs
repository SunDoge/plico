//! Move the vertical thumb up to increase the value.
//! @name Vertical

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 45.,
        |volume, ui| {
            row().gap(18.).align(Align::Center).show(ui, |ui| {
                slider("Volume", volume, 0. ..=100.).vertical(true).height(144.).show(ui);
                fmt!("{volume:.0}%").show(ui);
            });
        },
    );
}
