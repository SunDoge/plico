//! Edit multiple lines of wrapping text.
//! @family Controls

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "Add an example\nReview the release notes".to_owned(),
        |notes, ui| {
            text_area("Notes", notes).width(240.).height(116.).show(ui);
        },
    );
}
