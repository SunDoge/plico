//! Fit a raster image inside a bounded rounded frame.
//! @family Content

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    static PHOTO: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../../framebank/assets/shore.jpg"));
    image(&PHOTO).size(218., 158.).cover(true).radius(10.).show(ui);
}
