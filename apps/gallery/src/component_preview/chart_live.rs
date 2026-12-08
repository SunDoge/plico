//! Inspect a live sample with the pointer or the arrow keys.
//! @family Charts
use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || None,
        |state, ui| {
            column()
                .width_full()
                .gap(8.)
                .show(ui, |ui| crate::charts::retained::live(ui, state));
        },
    );
}
