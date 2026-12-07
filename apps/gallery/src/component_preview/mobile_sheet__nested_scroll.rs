//! Scroll a list or swipe across a shelf inside a draggable sheet.
//! @name Nested scrolling

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{SheetOptions, sheet};

struct State {
    open: bool,
    selected: Option<usize>,
    route_name: &'static str,
    zoom: f64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            selected: None,
            route_name: "Coastal",
            zoom: 1.,
        }
    }
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().gap(12.).align(Align::Start).show(ui, |ui| {
            if button("Choose a stop").show(ui).clicked() {
                state.open = true;
            }
            sheet(
                ui,
                &mut state.open,
                "Stops",
                SheetOptions {
                    detents: &[0.5, 0.92],
                    ..Default::default()
                },
                |ui| {
                    scroll().height(120.).width_percent(100.).show(ui, |ui| {
                        column().width_percent(100.).show(ui, |ui| {
                            for i in 0..12 {
                                ui.keyed(i, |ui| {
                                    if button(format!("Stop {}", i + 1)).height(40.).shrink(0.).show(ui).clicked() {
                                        state.selected = Some(i + 1);
                                    }
                                });
                            }
                        });
                    });
                    scroll().axis(ScrollAxis::Horizontal).height(42.).width_percent(100.).show(ui, |ui| {
                        row().show(ui, |ui| {
                            for route in ["Coastal", "Airport", "Mountain", "City"] {
                                ui.keyed(route, |ui| {
                                    if button(route).width(160.).shrink(0.).show(ui).clicked() {
                                        state.route_name = route;
                                    }
                                });
                            }
                        });
                    });
                    text_fmt(format_args!("{} route", state.route_name)).show(ui);
                    slider("Map scale", &mut state.zoom, 0.0..=4.0).show(ui);
                    if let Some(i) = state.selected {
                        text_fmt(format_args!("Selected stop {i}")).show(ui);
                    }
                },
            );
        });
    });
}
