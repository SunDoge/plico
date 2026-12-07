//! A draggable bottom sheet with medium and large detents.
//! @family Overlays

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{self, SheetOptions, sheet};

#[derive(Default)]
struct State {
    open: bool,
    no_dismiss: bool,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().gap(12.).align(Align::Start).show(ui, |ui| {
            switch("Require confirmation", &mut state.no_dismiss).show(ui);
            if button("Open filters").show(ui).clicked() {
                state.open = true;
            }
            sheet(
                ui,
                &mut state.open,
                "Filters",
                SheetOptions {
                    detents: &[0.5, 0.92],
                    no_dismiss: state.no_dismiss,
                    ..Default::default()
                },
                |ui| {
                    column().padding_x(16.).gap(12.).show(ui, |ui| {
                        text("Filters").aria_heading(1).show(ui);
                        if button("Apply filters").show(ui).clicked() {
                            mobile::close_modal(ui);
                        }
                    });
                },
            );
        });
    });
}
