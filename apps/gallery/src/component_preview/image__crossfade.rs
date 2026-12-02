//! Switch photos inside the same rounded frame.
//! @name Crossfade
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    static SHORE: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../../framebank/assets/shore.jpg"));
    static RIDGE: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../../framebank/assets/ridge.jpg"));
    let selection = cx.state(|| 0);
    let mut selected = selection.get();
    column(cx).gap(12).align(Align::Center) + |cx| {
        segmented_control(cx, &mut selected, &["Shore", "Ridge"]).label("Photo").changed();
        let (photo, name) = if selected == 0 { (&SHORE, "Shore") } else { (&RIDGE, "Ridge") };
        image(cx, photo).size(218., 158.).fit(ImageFit::Cover).radius(10.).aria_label(name).content_transition();
    };
    selection.set(selected);
}
