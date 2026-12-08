//! Compare weekly traffic by volume or share.
//! @family Charts
use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0,
        |value, ui| {
            column()
                .width_full()
                .gap(8.)
                .show(ui, |ui| crate::charts::retained::visits(ui, value));
        },
    );
}
