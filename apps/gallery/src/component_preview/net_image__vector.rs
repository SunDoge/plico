//! A self-contained vector image holds its intrinsic size at any bitmap budget.
//! @family Content
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    static LOGO: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../assets/plico.svg"));
    let arrival = cx.state(|| None);
    let cropping = cx.state(|| false);
    let mut cover = cropping.get();
    column(cx).gap(8).align(Align::Start) + |cx| {
        row(cx).gap(6) + |cx| {
            if button(cx).text("Load logo").clicked() {
                arrival.set(Some(cx.time().now));
            }
            checkbox(cx, "Crop to fill", &mut cover);
        };
        let source = arrival.get().map(|at| NetImageSource {
            asset: &LOGO,
            arrived_at: Some(at),
        });
        net_image(
            cx,
            source,
            NetImageOptions {
                fit: if cover { ImageFit::Cover } else { ImageFit::Contain },
                ..Default::default()
            },
        ).aria_label("Plico logo").size(160., 80.);
        column(cx).width(32.).height(32.).align(Align::Start) + |cx| {
            if source.is_some() {
                net_image(
                    cx,
                    source,
                    NetImageOptions {
                        max_side: 8,
                        ..Default::default()
                    },
                ).aria_label("Original logo");
            }
        };
    };
    cropping.set(cover);
}
