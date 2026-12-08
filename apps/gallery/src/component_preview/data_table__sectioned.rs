//! Browse a grouped build history with expanded rows for failures.
//! @name Grouped rows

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
            let columns = [TableColumnSpec::new("build", "Build history")];
            column().width(320.).show(ui, |ui| {
                data_table().height(204.).aria_label("Build history").section_headers(|i| i.is_multiple_of(6)).rows(
                    ui,
                    state,
                    &columns,
                    26,
                    |i| (i as u64).into(),
                    |i| {
                        if i.is_multiple_of(6) { format!("Batch {}", i / 6 + 1) } else { format!("Run {i}") }
                    },
                    |ui, i, _| {
                        if i.is_multiple_of(6) {
                            fmt!("Batch {}", i / 6 + 1).show(ui);
                        } else {
                            column().min_height(if i % 3 == 1 { 60. } else { 22. }).show(ui, |ui| {
                                fmt!("Run {i}").show(ui);
                                if i % 3 == 1 {
                                    text("Integration checks failed").show(ui);
                                }
                            });
                        }
                    },
                );
            });
        },
    );
}
