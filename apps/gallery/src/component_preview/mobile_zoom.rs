//! Pinch or double tap the photograph, then drag to pan while zoomed.
//! @family Navigation
use plico::{
    prelude::*,
    widgets::mobile::{ZoomOptions, ZoomState, zoomable},
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    static PHOTO: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../../framebank/assets/shore.jpg"));
    let state = cx.state(ZoomState::default);
    let mut view = state.get();
    if button(cx).text("Reset view").clicked() {
        view.reset();
    }
    column(cx).width(280.).height(180.) + |cx| {
        zoomable(
            cx,
            "Shore photograph",
            &mut view,
            ZoomOptions::default(),
            |cx| {
                image(cx, &PHOTO).size(280., 180.).fit(ImageFit::Cover);
            },
        );
    };
    text!(
        cx,
        "Scale {:.2} · X {:.1} · Y {:.1}",
        view.scale,
        view.x,
        view.y
    );
    state.set(view);
}
