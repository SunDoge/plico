//! Floating action with Cupertino and Material press feedback.
//! @family Navigation

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{Look, floating_button};

#[derive(Default)]
struct State {
    platform: usize,
    count: u32,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        column().align(Align::Center).gap(16.).show(ui, |ui| {
            segmented(&mut state.platform, &["Cupertino", "Material"]).aria_label("Appearance").show(ui);
            let look = if state.platform == 0 { Look::Cupertino } else { Look::Material };
            if floating_button(ui, "Add folder", Some(&crate::icons::PLUS), look) {
                state.count += 1;
            }
            text_fmt(format_args!("Folders: {}", state.count)).show(ui);
        });
    });
}
