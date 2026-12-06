//! Show measured progress in a circular indicator.
//! @family Feedback

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0.65,
        |fraction, ui| {
            column().gap(12.).align(Align::Center).show(ui, |ui| {
                let size = f32::from(ui.theme().metrics.font_size) * 2.5;
                progress_ring(ui, *fraction as f32, size);
                slider("Completion", fraction, 0.0..=1.0).width(200.).show(ui);
            });
        },
    );
}
