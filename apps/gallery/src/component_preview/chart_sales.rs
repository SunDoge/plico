//! Select a month or shuffle the animated sales bars.
//! @family Charts
use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(crate::charts::retained::Sales::default, |state, ui| {
        column()
            .width_full()
            .gap(8.)
            .show(ui, |ui| crate::charts::retained::sales(ui, state));
    });
}
