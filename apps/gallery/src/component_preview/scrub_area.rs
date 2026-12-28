use plico_tree::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(80., |value, ui| {
        column().gap(10.).show(ui, |ui| {
            scrub_area(value, 0.0..=100., 1.).size(160., 36.).align(Align::Center).justify(Justify::Center)
                .background(Color::Panel).radius(8.).child(text("Drag to adjust")).show(ui);
            text(format!("Opacity {value:.0}%")).show(ui);
        });
    });
}
