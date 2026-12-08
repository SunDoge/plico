//! Snap to a tick in increments of 20 percent.
//! @name Stepped

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 40.,
        |percent, ui| {
            column().width(220.).gap(10.).show(ui, |ui| {
                fmt!("Volume: {percent:.0}%").show(ui);
                slider("Volume", percent, 0. ..=100.).width(220.).step(20.).show(ui);
            });
        },
    );
}
