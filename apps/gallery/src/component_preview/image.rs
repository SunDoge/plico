//! Fit a raster image inside a bounded rounded frame.
//! @family Content

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    static PHOTO: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../../framebank/assets/shore.jpg"));
    column(cx).width(218.).height(158.).clip(true).radius(10.) + |cx| {
        image(cx, &PHOTO).size(218., 158.).fit(ImageFit::Cover);
    };
}
