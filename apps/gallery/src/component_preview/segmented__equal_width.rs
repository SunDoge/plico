//! Allocate the same space to short and long segment labels.
//! @name Equal width

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0,
        |selected, ui| {
            column().width_full().max_width(340.).show(ui, |ui| {
                segmented(selected, &["Day", "Full work week", "Month"])
                    .aria_label("Time range")
                    .fill_equally()
                    .show(ui);
            });
        },
    );
}
