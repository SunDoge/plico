use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 80.,
        |value, ui| {
            column().gap(10.).show(ui, |ui| {
                scrub_area(value, 0.0..=100., 1.)
                    .size(160., 36.)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .background(Color::Panel)
                    .radius(8.)
                    .show(ui, |ui| {
                        text("Drag to adjust").show(ui);
                    });
                text(format!("Opacity {value:.0}%")).show(ui);
            });
        },
    );
}
