//! Compare disabled buttons with their active counterparts.
//! @name Disabled

use plico_tree::prelude::*;

use super::support::controls::button_appearances;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().gap(10.).align(Align::Center).show(ui, |ui| {
        button_appearances(ui, false);
        button_appearances(ui, true);
    });
}
