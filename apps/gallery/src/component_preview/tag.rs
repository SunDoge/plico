//! Remove a removable tag by selecting its close button.
//! @family Feedback

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(false, |removed, ui| {
        if *removed {
            button("Restore tag").on_click(|| *removed = false).show(ui);
        } else if tag("Rust").removable().show(ui) {
            *removed = true;
            ui.request_rebuild();
        }
    });
}
