//! Compare standard, primary, and ghost buttons.
//! @name Appearances

use plico_tree::prelude::*;

use super::support::controls::button_appearances;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value("None", |selected, ui| {
        let mut next = *selected;
        column().gap(14.).align(Align::Center).show(ui, |ui| {
            next = button_appearances(ui, false).unwrap_or(next);
            fmt!("Last pressed: {next}").color(Color::Muted).show(ui);
        });
        ui.set_if_changed(selected, next);
    });
}
