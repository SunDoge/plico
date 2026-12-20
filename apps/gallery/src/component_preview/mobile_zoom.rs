//! Pinch or double tap the photograph, then drag to pan while zoomed.
//! @family Navigation

use crate::demo_photos::SHORE;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{ZoomOptions, ZoomState, zoomable};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(ZoomState::default, |view, ui| {
        column().gap(12.).align(Align::Start).show(ui, |ui| {
            if button("Reset view").show(ui).clicked() {
                view.reset();
            }
            column().width(280.).height(180.).show(ui, |ui| {
                zoomable(ui, "Shore photograph", view, ZoomOptions::default(), |ui| {
                    image(&SHORE).size(280., 180.).cover(true).show(ui);
                });
            });
            fmt!(
                "Scale {:.2} · X {:.1} · Y {:.1}",
                view.scale,
                view.x,
                view.y
            ).show(ui);
        });
    });
}
