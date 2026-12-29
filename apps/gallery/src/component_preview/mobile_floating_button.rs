//! Floating action with Cupertino and Material press feedback.
//! @family Navigation

use super::support::controls::mobile_appearance;
use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{Look, floating_button};

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(0u32, |count, ui| {
        column().align(Align::Center).gap(16.).show(ui, |ui| {
            let look = mobile_appearance(ui, Look::Cupertino);
            if floating_button(ui, "Add folder", Some(&crate::icons::PLUS), look) {
                *count += 1;
            }
            fmt!("Folders: {}", *count).show(ui);
        });
    });
}
