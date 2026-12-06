//! Point at a platform to see its share of users.
//! @family Charts
use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || None,
        |state, ui| {
            column()
                .width_full()
                .gap(8.)
                .show(ui, |ui| crate::charts::retained::donut(ui, state));
        },
    );
}
