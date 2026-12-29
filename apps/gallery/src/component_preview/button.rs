use plico_tree::prelude::*;

use super::support::controls::centered_row;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(0u32, |count, ui| {
        column().gap(14.).align(Align::Center).show(ui, |ui| {
            centered_row().show(ui, |ui| {
                button("Add one").primary().on_click(|| *count += 1).show(ui);
                button("Reset").ghost().on_click(|| *count = 0).show(ui);
                button("Unavailable").disabled(true).show(ui);
            });
            fmt!("Count: {}", *count).color(Color::Muted).show(ui);
        });
    });
}
