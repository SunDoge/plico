//! A discrete measurement with warning and critical levels.
//! @family Feedback

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 6.,
        |value, ui| {
            column().width(216.).gap(10.).show(ui, |ui| {
                gauge("Memory pressure", *value, 0. ..=10.)
                    .segments(10)
                    .levels(MeterLevels {
                        warning: Some(7.),
                        critical: Some(9.),
                    })
                    .show(ui);
                slider("Pressure", value, 0. ..=10.).step(1.).show(ui);
            });
        },
    );
}
