//! Choose a star rating.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 3,
        |stars, ui| {
            column().gap(10.).align(Align::Center).show(ui, |ui| {
                rating(ui, "Rating", stars, 5);
                fmt!("{stars} of 5").show(ui);
            });
        },
    );
}
