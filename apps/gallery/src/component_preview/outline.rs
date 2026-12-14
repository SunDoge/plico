//! Browse a virtualized hierarchy with expandable rows.
//! @family Collections

use plico_tree::prelude::*;

use super::support::file_tree::{ROOTS, children, label};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || {
            let mut state = OutlineState::default();
            state.selection = Some(Default::default());
            state.set_expanded(1u8, true);
            state
        },
        |state, ui| {
            column().width(250.).show(ui, |ui| {
                outline().height(168.).aria_label("Files").generation(1).rows(
                    ui,
                    state,
                    ROOTS,
                    children,
                    |&id| u64::from(id).into(),
                    label,
                    |ui, id| {
                        text(label(id)).show(ui);
                    },
                );
            });
        },
    );
}
