//! Scroll the card through its viewport to compare visibility thresholds and preload margins.
//! @name Visibility thresholds
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width_full().max_width(320.).gap(8.).show(ui, |ui| {
        let visible = scroll().aria_label("Scroll viewport").height(120.).background(Color::Panel).show(ui, |ui| {
            column().width_full().height(144.).shrink(0.).align(Align::Center).justify(Justify::Center)
                .show(ui, |ui| {
                    text("Scroll down to reveal the card").color(Color::Muted).show(ui);
                });
            let states = column().width_full().height(80.).shrink(0.).background(Color::Accent).radius(8.)
                .align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                    text("Observed card").color(Color::OnAccent).show(ui);
                    [
                        ui.in_view(0., Edges::all(32.)),
                        ui.in_view(0., Edges::all(0.)),
                        ui.in_view(0.5, Edges::all(0.)),
                        ui.in_view(1., Edges::all(0.)),
                    ]
                }).inner;
            box_().height(144.).shrink(0.).show(ui);
            states
        }).inner;
        for (label, active) in ["Within 32 px", "In view", "Half visible", "Fully visible"].into_iter().zip(visible)
        {
            ui.keyed(label, |ui| {
                fmt!("{label} · {}", if active { "yes" } else { "no" }).show(ui);
            });
        }
    });
}
