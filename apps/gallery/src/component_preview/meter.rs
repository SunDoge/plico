//! Compare a measurement against warning and critical levels.
//! @family Feedback

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(76., |usage, ui| {
        column().width(216.).gap(16.).show(ui, |ui| {
            gauge("Disk usage", *usage, 0.0..=100.0).levels(MeterLevels {
                warning: Some(80.),
                critical: Some(95.),
            }).show(ui);
            slider("Adjust usage", usage, 0.0..=100.0).show(ui);
        });
    });
}
