//! Choose a sample picture or drop a file to inspect the offer.
//! @family Content

use crate::demo_photos::{GARDEN, SHORE};
use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, false),
        |(garden, received), ui| {
            column().align(Align::Center).gap(8.).show(ui, |ui| {
                let response = plico_ui::image_well("Choose picture").show(ui, |ui| {
                    image(if *garden { &GARDEN } else { &SHORE })
                        .size(76., 76.)
                        .cover(true)
                        .radius(8.)
                        .show(ui);
                });
                if response.choose || !response.dropped.is_empty() {
                    *garden ^= response.choose;
                    *received = !response.dropped.is_empty();
                    ui.request_rebuild();
                }
                text(if *received {
                    "Drop received"
                } else if *garden {
                    "Garden"
                } else {
                    "Shore"
                })
                .show(ui);
            });
        },
    );
}
