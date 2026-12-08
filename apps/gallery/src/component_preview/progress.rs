use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0.4,
        |fraction, ui| {
            column().width(220.).gap(12.).show(ui, |ui| {
                progress(ui, "Upload", *fraction as f32);
                slider("Completion", fraction, 0.0..=1.0).width(220.).show(ui);
            });
        },
    );
}
