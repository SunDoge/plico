//! A self-contained vector image holds its intrinsic size at any bitmap budget.
//! @family Content

use std::time::Duration;

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    static LOGO: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../assets/plico.svg"));
    ui.local(
        || (None::<Duration>, false),
        |(arrival, cover), ui| {
            let previous = (*arrival, *cover);
            column().gap(8.).align(Align::Start).show(ui, |ui| {
                row().gap(6.).show(ui, |ui| {
                    if button("Load logo").show(ui).clicked() {
                        *arrival = Some(ui.now());
                    }
                    checkbox("Crop to fill", &mut *cover).show(ui);
                });
                let source = arrival.map(|at| NetImageSource {
                    asset: &LOGO,
                    arrived_at: Some(at),
                });
                net_image(
                    source,
                    NetImageOptions {
                        fit: if *cover { ImageFit::Cover } else { ImageFit::Contain },
                        ..Default::default()
                    },
                ).aria_label("Plico logo").size(160., 80.).show(ui);
                column().width(32.).height(32.).align(Align::Start).show(ui, |ui| {
                    if source.is_some() {
                        net_image(
                            source,
                            NetImageOptions {
                                max_side: 8,
                                ..Default::default()
                            },
                        ).aria_label("Original logo").show(ui);
                    }
                });
            });
            if (*arrival, *cover) != previous {
                ui.request_rebuild();
            }
        },
    );
}
