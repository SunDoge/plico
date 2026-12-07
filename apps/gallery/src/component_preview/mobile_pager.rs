//! Swipe between pages or select one programmatically.
//! @family Navigation

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{page_dots, page_view};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let names = ["Inbox", "Projects", "Notes", "Archive", "Trash"];
    ui.local(
        || 0usize,
        |page, ui| {
            column().width_percent(100.).gap(8.).show(ui, |ui| {
                row().gap(8.).show(ui, |ui| {
                    if button("Previous").show(ui).clicked() {
                        *page = page.saturating_sub(1);
                    }
                    if button("Next").show(ui).clicked() {
                        *page = (*page + 1).min(names.len() - 1);
                    }
                });
                column().height(180.).width_percent(100.).show(ui, |ui| {
                    page_view(ui, "Pages", page, names.len(), |ui, i| {
                        column().size_full().align(Align::Center).justify(Justify::Center).background(Color::Panel)
                            .show(ui, |ui| {
                                text(names[i]).aria_heading(2).show(ui);
                            });
                    });
                });
                page_dots(ui, *page, names.len());
                text_fmt(format_args!("Page {} of {}", *page + 1, names.len())).show(ui);
            });
        },
    );
}
