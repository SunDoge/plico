//! Dismiss and restore a notification inline.
//! @family Feedback

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || true,
        |visible, ui| {
            column().width_full().max_width(390.).gap(8.).show(ui, |ui| {
                notification(ui, "Changes saved", visible, Tone::Success);
                if !*visible && button("Show notification").show(ui).clicked() {
                    *visible = true;
                }
            });
        },
    );
}
