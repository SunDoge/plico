//! Compare the same latency samples on linear and logarithmic axes.
//! @family Charts
use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || true,
        |value, ui| {
            column()
                .width_full()
                .gap(8.)
                .show(ui, |ui| crate::charts::retained::latency(ui, value));
        },
    );
}
