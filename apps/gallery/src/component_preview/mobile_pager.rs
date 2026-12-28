//! Swipe between pages or select one programmatically.
//! @family Navigation

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{page_dots, page_view};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let names = ["Inbox", "Projects", "Notes", "Archive", "Trash"];
    ui.local_value(0usize, |page, ui| {
        column().width_full().gap(8.).show(ui, |ui| {
            row().gap(8.).show(ui, |ui| {
                button("Previous").on_click(|| *page = page.saturating_sub(1)).show(ui);
                button("Next").on_click(|| *page = (*page + 1).min(names.len() - 1)).show(ui);
            });
            column().size(FULL, 180.).show(ui, |ui| {
                page_view(ui, "Pages", page, names.len(), |ui, i| {
                    column().size_full().center().background(Color::Panel).child(text(names[i]).aria_heading(2))
                        .show(ui);
                });
            });
            page_dots(ui, *page, names.len());
            fmt!("Page {} of {}", *page + 1, names.len()).show(ui);
        });
    });
}
