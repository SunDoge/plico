//! Double-click or press Enter to edit a label in place.
//! @family Controls

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "release-notes.md".to_owned(),
        |label, ui| {
            editable_text(label).show(ui);
        },
    );
}
