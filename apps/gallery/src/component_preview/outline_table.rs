//! Show multiple columns in a virtualized hierarchy.
//! @family Collections

use plico_tree::prelude::*;

use super::support::file_tree::{ROOTS, children, label};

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
            let mut columns = [
                TableColumnSpec::new("name", "File"),
                TableColumnSpec::new("type", "Type"),
            ];
            columns[0].width = 160.;
            columns[1].width = 72.;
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
