//! Present the next action when a collection is empty.
//! @family Feedback

use plico_tree::prelude::*;

#[rustfmt::skip]
#[plico_tree::component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |created, ui| {
            if *created {
                text("Project created").show(ui);
            } else {
                let clicked = column().width_full().max_width(350.).show(ui, |ui| {
                    empty_state("No projects", "Start by adding a project.", Some("Add project")).show(ui)
                }).inner;
                if clicked {
                    *created = true;
                    ui.request_rebuild();
                }
            }
        },
    );
}
