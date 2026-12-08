//! Scroll through 500 fixed-height rows with only visible rows mounted.
//! @family Collections

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width(244.).show(ui, |ui| {
        virtual_list(ui, 500, 30., 172., None, |ui, index| {
            row().size_full().align(Align::Center).padding_x(8.).show(ui, |ui| {
                fmt!("Build {}", index + 1).show(ui);
            });
        });
    });
}
