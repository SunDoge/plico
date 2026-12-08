//! Scroll a column vertically or a row horizontally.
//! @family Layout

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width(246.).gap(16.).show(ui, |ui| {
        scroll().aria_label("Vertical items").width_full().height(104.).background(Color::Panel).show(ui, |ui| {
            for index in 0..12 {
                column().key(index).padding(6.).width_full().show(ui, |ui| {
                    fmt!("Vertical item {}", index + 1).show(ui);
                });
            }
        });
        scroll().aria_label("Horizontal cards").axis(ScrollAxis::Horizontal).width_full().height(36.).gap(8.)
            .background(Color::Panel).show(ui, |ui| {
                for index in 0..8 {
                    column().key(index).width(86.).show(ui, |ui| {
                        fmt!("Card {}", index + 1).show(ui);
                    });
                }
            });
    });
}
