//! Remove a removable tag by selecting its close button.
//! @family Feedback

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |removed, ui| {
            if *removed {
                if button("Restore tag").show(ui).clicked() {
                    *removed = false;
                    ui.request_rebuild();
                }
            } else if tag("Rust").removable().show(ui) {
                *removed = true;
                ui.request_rebuild();
            }
        },
    );
}
