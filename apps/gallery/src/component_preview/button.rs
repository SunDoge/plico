use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0u32,
        |count, ui| {
            column().gap(14.).align(Align::Center).show(ui, |ui| {
                row().gap(8.).wrap(true).justify(Justify::Center).show(ui, |ui| {
                    if button("Add one").primary().show(ui).clicked() {
                        *count += 1;
                    }
                    if button("Reset").ghost().show(ui).clicked() {
                        *count = 0;
                    }
                    button("Unavailable").disabled(true).show(ui);
                });
                fmt!("Count: {}", *count).color(Color::Muted).show(ui);
            });
        },
    );
}
