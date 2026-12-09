use plico_tree::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let count = ui.state(|| 0u32);
    column().gap(14.).align(Align::Center).show(ui, |ui| {
        row().gap(8.).wrap(true).justify(Justify::Center).show(ui, |ui| {
            if button("Add one").primary().show(ui).clicked() {
                count.set(count.get() + 1);
            }
            if button("Reset").ghost().show(ui).clicked() {
                count.set(0);
            }
            button("Unavailable").disabled(true).show(ui);
        });
        fmt!("Count: {}", count.get()).color(Color::Muted).show(ui);
    });
}
