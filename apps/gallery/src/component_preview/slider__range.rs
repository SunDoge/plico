//! Adjust two thumbs to choose a price range.
//! @name Range

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (20., 75.),
        |(low, high), ui| {
            column().width(220.).gap(10.).show(ui, |ui| {
                fmt!("${low:.0} to ${high:.0}").show(ui);
                range_slider("Price", low, high, 0. ..=100.).width(220.).show(ui);
            });
        },
    );
}
