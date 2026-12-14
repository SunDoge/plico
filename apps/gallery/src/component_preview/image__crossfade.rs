//! Switch photos inside the same rounded frame.
//! @name Crossfade
use crate::demo_photos::{RIDGE, SHORE};
use plico_tree::prelude::*;

use super::support::photos::framed_photo;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0,
        |selected, ui| {
            column().gap(12.).align(Align::Center).show(ui, |ui| {
                segmented(selected, &["Shore", "Ridge"]).aria_label("Photo").show(ui);
                let (photo, name) = if *selected == 0 { (&SHORE, "Shore") } else { (&RIDGE, "Ridge") };
                framed_photo(photo).aria_label(name).content_transition().show(ui);
            });
        },
    );
}
