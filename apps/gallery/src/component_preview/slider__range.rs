//! Adjust two thumbs to choose a price range.
//! @name Range

use plico_tree::Ui;

use super::support::controls::price_range;

pub(super) fn preview(ui: &mut Ui<'_>) {
    price_range(ui, (20., 75.), 0.);
}
