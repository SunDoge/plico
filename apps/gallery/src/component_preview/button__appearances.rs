//! Compare standard, primary, and ghost buttons.
//! @name Appearances

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "None",
        |selected, ui| {
            let mut next = *selected;
            column().gap(14.).align(Align::Center).show(ui, |ui| {
                row().gap(8.).wrap(true).justify(Justify::Center).show(ui, |ui| {
                    if button("Standard").show(ui).clicked() {
                        next = "Standard";
                    }
                    if button("Primary").primary().show(ui).clicked() {
                        next = "Primary";
                    }
                    if button("Ghost").ghost().show(ui).clicked() {
                        next = "Ghost";
                    }
                });
                text_fmt(format_args!("Last pressed: {next}")).color(Color::Muted).show(ui);
            });
            if next != *selected {
                *selected = next;
                ui.request_rebuild();
            }
        },
    );
}
