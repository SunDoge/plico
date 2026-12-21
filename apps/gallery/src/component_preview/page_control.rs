//! Drag across the dots or use the arrow keys to change page.
//! @family Navigation

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0usize,
        |page, ui| {
            column().align(Align::Center).gap(8.).show(ui, |ui| {
                fmt!("Page {} of 5", *page + 1).show(ui);
                plico_ui::page_control("Pages", page, 5).show(ui);
            });
        },
    );
}
