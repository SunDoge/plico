//! Scroll through mixed-height rows measured as they become visible.
//! @family Collections

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width(244.).show(ui, |ui| {
        each(0..500).estimated_item_height(48.).height(172.).show(ui, |ui, index| {
            column().width_full().padding(8.).gap(4.).show(ui, |ui| {
                fmt!("Build {}", index + 1).show(ui);
                if index.is_multiple_of(3) {
                    text("Awaiting a worker").color(Color::Muted).show(ui);
                }
            });
        });
    });
}
