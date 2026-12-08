//! Scroll and select items in a virtual grid.
//! @family Collections

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || Some(0usize),
        |selected, ui| {
            virtual_grid_view(72, 96., 46.)
                .width(Length::Percent(100.))
                .height(180.)
                .aria_label("Projects")
                .select(selected)
                .cells_labeled(
                    ui,
                    |index| index as u64,
                    |index| format!("Project {}", index + 1),
                    |ui, index| {
                        text(format!("Project {}", index + 1))
                            .semantic_hidden()
                            .show(ui);
                    },
                );
        },
    );
}
