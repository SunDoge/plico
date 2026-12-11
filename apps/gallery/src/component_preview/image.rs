//! Fit a raster image inside a bounded rounded frame.
//! @family Content

use crate::demo_photos::SHORE;
use plico_tree::Ui;

use super::support::photos::framed_photo;

pub(super) fn preview(ui: &mut Ui<'_>) {
    framed_photo(&SHORE).show(ui);
}
