//! Inspect the retained elements in a small editable view.
//! @family Tools
//! @tall

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().size_full().show(ui, |ui| {
        inspector(ui, true, |ui| {
            column().gap(12.).padding(8.).show(ui, |ui| {
                text("Sample content").show(ui);
                button("Action").show(ui);
            });
        });
    });
}
