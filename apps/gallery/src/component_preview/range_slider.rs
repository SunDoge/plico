//! Adjust the two endpoints of a numeric range.
//! @family Controls

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (20., 75.),
        |(low, high), ui| {
            column().width(240.).gap(12.).show(ui, |ui| {
                range_slider("Price", low, high, 0. ..=100.).width(240.).show(ui);
                fmt!("${low:.0} to ${high:.0}").show(ui);
            });
        },
    );
}
