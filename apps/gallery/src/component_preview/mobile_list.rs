//! Grouped rows with accessories and platform-specific disclosure and press feedback.
//! @family Navigation

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{self, Look, RowOptions};

#[derive(Default)]
struct State {
    appearance: usize,
    selected: &'static str,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().width_percent(100.).gap(12.).show(ui, |ui| {
            segmented(&mut state.appearance, &["Cupertino", "Material"]).aria_label("Appearance").show(ui);
            let look = if state.appearance == 0 { Look::Cupertino } else { Look::Material };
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
                        state.selected = title;
                    }
                },
            );
            text_fmt(format_args!("Selected: {}", state.selected)).show(ui);
        });
    });
}
