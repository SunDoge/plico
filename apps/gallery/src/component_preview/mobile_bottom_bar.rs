//! A destination bar with a count badge and platform-specific selection treatment.
//! @family Navigation

use super::support::controls::mobile_appearance;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{self, BottomBarOptions, Destination, Look};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let items = [
        Destination {
            label: "Folders",
            icon: Some(&crate::icons::FOLDER),
            badge: "",
        },
        Destination {
            label: "Messages",
            icon: Some(&crate::icons::MESSAGE_SQUARE),
            badge: "3",
        },
        Destination {
            label: "Archive",
            icon: Some(&crate::icons::ARCHIVE),
            badge: "",
        },
    ];
    ui.local_value(0usize, |page, ui| {
        column().width_full().max_width(px(440.)).gap(16.).show(ui, |ui| {
            let look = mobile_appearance(ui, Look::Material);
            text(items[*page].label).aria_heading(1).font_size(22.).weight(600).show(ui);
            mobile::bottom_bar(
                ui,
                page,
                &items,
                BottomBarOptions {
                    label: Some("Destinations"),
                    look,
                },
            );
        });
    });
}
