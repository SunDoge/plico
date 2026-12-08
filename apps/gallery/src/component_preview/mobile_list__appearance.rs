//! Change the appearance of a group of mobile controls together.
//! @name Inherited appearance

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{self, Look, RowOptions};

struct State {
    appearance: usize,
    online: bool,
    privacy: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            appearance: 0,
            online: true,
            privacy: false,
        }
    }
}

#[rustfmt::skip]
#[plico_tree::component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().width_percent(100.).gap(12.).show(ui, |ui| {
            segmented(&mut state.appearance, &["System", "Cupertino", "Material"]).aria_label("Appearance").show(ui);
            let look = [Look::Automatic, Look::Cupertino, Look::Material][state.appearance];
            mobile::with_look(ui, look, |ui| {
                row().align(Align::Center).gap(8.).show(ui, |ui| {
                    text("Notifications").show(ui);
                    mobile::mobile_switch("Allow notifications", &mut state.online, Look::Automatic).show(ui);
                });
                mobile::with_look(ui, Look::Material, |ui| {
                    mobile::list_row(ui, "Material example", RowOptions::default(), |_| {}, |_| {});
                });
                if mobile::list_row(ui, "Privacy", RowOptions::default(), |_| {}, |_| {}) {
                    state.privacy = true;
                }
                mobile::sheet(
                    ui,
                    &mut state.privacy,
                    "Privacy settings",
                    Default::default(),
                    |ui| {
                        if mobile::list_row(ui, "Done", RowOptions::default(), |_| {}, |_| {}) {
                            mobile::close_modal(ui);
                        }
                    },
                );
            });
        });
    });
}
