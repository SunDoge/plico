//! Show a host-provided photograph, a fresh cache hit, or its pending placeholder.
//! @family Content

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    static PHOTO: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../../framebank/assets/shore.jpg"));
    let arrival = cx.state(|| None);
    let skip = cx.state(|| false);
    let mut no_fade = skip.get();
    column(cx).gap(8).align(Align::Start) + |cx| {
        row(cx).gap(6) + |cx| {
            if button(cx).text("Load photo").clicked() {
                arrival.set(Some(Some(cx.time().now)));
            }
            if button(cx).text("Use cached photo").clicked() {
                arrival.set(Some(None));
            }
            if button(cx).text("Clear").clicked() {
                arrival.set(None);
            }
        };
        checkbox(cx, "Skip fade", &mut no_fade);
        let source = arrival.get().map(|arrived_at| NetImageSource {
            asset: &PHOTO,
            arrived_at,
        });
        net_image(
            cx,
            source,
            NetImageOptions {
                no_fade,
                ..Default::default()
            },
        ).aria_label("Coast photograph").size(192., 100.).radius(8.);
        column(cx).width(48.).height(48.).align(Align::Start) + |cx| {
            if source.is_some() {
                net_image(
                    cx,
                    source,
                    NetImageOptions {
                        max_side: 48,
                        no_fade,
                        ..Default::default()
                    },
                ).aria_label("Coast thumbnail");
            }
        };
    };
    skip.set(no_fade);
}
