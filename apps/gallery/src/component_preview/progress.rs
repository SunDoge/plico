use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(0.4, |fraction, ui| {
        column().width(220.).gap(12.).show(ui, |ui| {
            progress_bar("Upload", *fraction as f32).heading(true).show(ui);
            slider("Completion", fraction, 0.0..=1.0).width(220.).show(ui);
        });
    });
}
