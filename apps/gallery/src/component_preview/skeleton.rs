//! Show a shimmer while content loads.
//! @family Feedback

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().gap(10.).show(ui, |ui| {
        skeleton(ui, 135., 20., true);
        skeleton(ui, 220., 12., true);
        skeleton(ui, 184., 12., true);
    });
}
