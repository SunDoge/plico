//! Slide a navigation panel in from either edge.
//! @family Navigation

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{self, DrawerOptions, drawer};

#[derive(Default)]
struct State {
    open: bool,
    end: bool,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().gap(12.).align(Align::Start).show(ui, |ui| {
            switch("Right edge", &mut state.end).show(ui);
            if button("Open drawer").show(ui).clicked() {
                state.open = true;
            }
            drawer(
                ui,
                &mut state.open,
                "Navigation",
                DrawerOptions {
                    end: state.end,
                    ..Default::default()
                },
                |ui| {
                    if button("Done").show(ui).clicked() {
                        mobile::close_modal(ui);
                    }
                },
            );
        });
    });
}
