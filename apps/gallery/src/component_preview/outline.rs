//! Browse a virtualized hierarchy with expandable rows.
//! @family Collections

use plico_tree::prelude::*;

use super::support::file_tree::{ROOTS, children, label, state};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(state, |state, ui| {
        column().width(250.).show(ui, |ui| {
            outline(ROOTS, children, label).height(168.).aria_label("Files").generation(1).show(ui, state, |ui, id| {
                text(label(id)).show(ui);
            });
        });
    });
}
