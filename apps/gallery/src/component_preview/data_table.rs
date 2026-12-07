//! Scroll and select cells in a table with virtualized rows.
//! @family Collections

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || {
            let mut state = TableState::default();
            state.selection = Some(Default::default());
            state
        },
        |state, ui| {
            let mut columns = [
                TableColumnSpec::new("project", "Project"),
                TableColumnSpec::new("status", "Status"),
            ];
            columns[0].width = 130.;
            columns[1].width = 90.;
            column().width_full().max_width(px(360.)).show(ui, |ui| {
                data_table().height(180.).cell_select(true).aria_label("Recent builds").rows(
                    ui,
                    state,
                    &columns,
                    120,
                    |index| (index as u64).into(),
                    |index| format!("Build {}", index + 1),
                    |ui, index, column| {
                        if column == 0 {
                            fmt!("Build {}", index + 1).show(ui);
                        } else {
                            text(if index.is_multiple_of(5) { "Queued" } else { "Ready" }).show(ui);
                        }
                    },
                );
            });
        },
    );
}
