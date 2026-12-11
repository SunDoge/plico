//! Show multiple columns in a virtualized hierarchy.
//! @family Collections

use plico_tree::prelude::*;

use super::support::file_tree::{ROOTS, children, label};

use super::support::table::fixed_column;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || {
            let mut state = OutlineTableState::default();
            state.table.selection = Some(Default::default());
            state.set_expanded(1u8, true);
            state
        },
        |state, ui| {
            let columns = [
                fixed_column("name", "File", 160.),
                fixed_column("type", "Type", 72.),
            ];
            column().width_full().max_width(px(270.)).show(ui, |ui| {
                outline_table().height(168.).aria_label("Project files").generation(1).rows(
                    ui,
                    state,
                    &columns,
                    ROOTS,
                    children,
                    |&id| u64::from(id).into(),
                    label,
                    |ui, id, column| {
                        text(if column == 0 {
                            label(id)
                        } else if *id == 1 { "Folder" } else { "File" }).show(ui);
                    },
                );
            });
        },
    );
}
