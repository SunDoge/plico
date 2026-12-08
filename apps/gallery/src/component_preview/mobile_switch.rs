//! Platform-sized switch with an animated track and thumb.
//! @family Controls

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{Look, mobile_switch};

#[derive(Default)]
struct State {
    appearance: usize,
    value: bool,
    changes: u32,
}

#[rustfmt::skip]
#[plico_tree::component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().gap(12.).align(Align::Start).show(ui, |ui| {
            segmented(&mut state.appearance, &["Cupertino", "Material"]).aria_label("Appearance").show(ui);
            let look = if state.appearance == 0 { Look::Cupertino } else { Look::Material };
            row().align(Align::Center).gap(12.).show(ui, |ui| {
                text("Notifications").show(ui);
                if mobile_switch("Notifications", &mut state.value, look).show(ui) {
                    state.changes += 1;
                }
            });
            text_fmt(format_args!("Changes: {}", state.changes)).show(ui);
        });
    });
}
