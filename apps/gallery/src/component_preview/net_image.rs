//! Show a host-provided photograph, a fresh cache hit, or its pending placeholder.
//! @family Content

use std::time::Duration;

use crate::demo_photos::SHORE;
use plico_tree::prelude::*;

use super::support::photos::thumbnail;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (None::<Option<Duration>>, false),
        |(arrival, no_fade), ui| {
            let previous = (*arrival, *no_fade);
            column().gap(8.).align(Align::Start).show(ui, |ui| {
                row().gap(6.).show(ui, |ui| {
                    if button("Load photo").show(ui).clicked() {
                        *arrival = Some(Some(ui.now()));
                    }
                    if button("Use cached photo").show(ui).clicked() {
                        *arrival = Some(None);
                    }
                    if button("Clear").show(ui).clicked() {
                        *arrival = None;
                    }
                });
                checkbox("Skip fade", &mut *no_fade).show(ui);
                let source = arrival.map(|arrived_at| NetImageSource {
                    asset: &SHORE,
                    arrived_at,
                });
                net_image(
                    source,
                    NetImageOptions {
                        no_fade: *no_fade,
                        ..Default::default()
                    },
                ).aria_label("Coast photograph").size(192., 100.).radius(8.).show(ui);
                thumbnail(
                    ui,
                    source,
                    "Coast thumbnail",
                    48.,
                    NetImageOptions {
                        max_side: 48,
                        no_fade: *no_fade,
                        ..Default::default()
                    },
                );
            });
            if (*arrival, *no_fade) != previous {
                ui.request_rebuild();
            }
        },
    );
}
