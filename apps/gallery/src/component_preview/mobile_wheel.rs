//! Spin through a list of sizes, or move the choice with the keyboard.
//! @family Controls

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::wheel;

#[derive(Default)]
struct State {
    index: usize,
    changes: u32,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let sizes = ["XS", "S", "M", "L", "XL", "2XL", "3XL", "4XL", "5XL", "6XL"];
    ui.local(State::default, |state, ui| {
        column().gap(8.).align(Align::Start).show(ui, |ui| {
            if wheel(ui, "Size", &mut state.index, &sizes) {
                state.changes += 1;
            }
            text_fmt(format_args!(
                "Size: {} ({})",
                sizes[state.index], state.changes
            )).show(ui);
        });
    });
}
