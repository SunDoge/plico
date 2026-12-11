//! Select a price range in ten-unit steps.
//! @name Stepped range

use plico_tree::Ui;

use super::support::controls::price_range;

pub(super) fn preview(ui: &mut Ui<'_>) {
    price_range(ui, (50., 50.), 10.);
}
