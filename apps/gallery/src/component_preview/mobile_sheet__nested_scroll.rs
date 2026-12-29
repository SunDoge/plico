//! Scroll a list or swipe across a shelf inside a draggable sheet.
//! @name Nested scrolling

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{SheetOptions, sheet};

#[derive(plico::Defaults)]
struct State {
    open: bool,
    selected: Option<usize>,
    #[initial("Coastal")]
    route_name: &'static str,
    #[initial(1.)]
    zoom: f64,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().gap(12.).align(Align::Start).show(ui, |ui| {
            button("Choose a stop").on_click(|| state.open = true).show(ui);
            sheet(
                ui,
                &mut state.open,
                "Stops",
                SheetOptions {
                    detents: &[0.5, 0.92],
                    ..Default::default()
                },
                |ui| {
                    scroll().size(FULL, 120.).show(ui, |ui| {
                        column().width_full().show(ui, |ui| {
                            for i in 0..12 {
                                ui.keyed(i, |ui| {
                                    button(format!("Stop {}", i + 1)).height(40.).shrink(0.)
                                        .on_click(|| state.selected = Some(i + 1)).show(ui);
                                });
                            }
                        });
                    });
                    scroll().axis(ScrollAxis::Horizontal).size(FULL, 42.).show(ui, |ui| {
                        row().show(ui, |ui| {
                            for route in ["Coastal", "Airport", "Mountain", "City"] {
                                ui.keyed(route, |ui| {
                                    button(route).width(160.).shrink(0.).on_click(|| state.route_name = route)
                                        .show(ui);
                                });
                            }
                        });
                    });
                    fmt!("{} route", state.route_name).show(ui);
                    slider("Map scale", &mut state.zoom, 0.0..=4.0).show(ui);
                    if let Some(i) = state.selected {
                        fmt!("Selected stop {i}").show(ui);
                    }
                },
            );
        });
    });
}
