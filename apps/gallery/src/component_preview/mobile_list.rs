//! Grouped rows with accessories and platform-specific disclosure and press feedback.
//! @family Navigation

use super::support::controls::mobile_appearance;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{self, Look, RowOptions};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value("", |selected, ui| {
        column().width_full().gap(12.).show(ui, |ui| {
            let look = mobile_appearance(ui, Look::Cupertino);
            mobile::section(
                ui,
                "Library",
                look,
                ["Downloads", "Archive"],
                |title| *title,
                |ui, title| {
                    let first = title == "Downloads";
                    if mobile::list_row(
                        ui,
                        title,
                        RowOptions {
                            look,
                            subtitle: if first { "On this device" } else { "" },
                            disclosure: first,
                        },
                        |ui| {
                            if first {
                                text("↓").show(ui);
                            }
                        },
                        |ui| {
                            if first {
                                text("12").show(ui);
                            }
                        },
                    ) {
                        *selected = title;
                    }
                },
            );
            fmt!("Selected: {}", *selected).show(ui);
        });
    });
}
