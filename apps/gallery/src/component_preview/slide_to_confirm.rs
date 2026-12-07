//! Drag the glass thumb to the far end to confirm the action.
//! @family Materials

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |confirmed, ui| {
            column().gap(12.).align(Align::Center).show(ui, |ui| {
                if liquid::slide_to_confirm(ui, "Slide to confirm", liquid::ActionState::Idle, 246.) {
                    *confirmed = true;
                    ui.request_rebuild();
                }
                if *confirmed {
                    text("Confirmed").show(ui);
                }
            });
        },
    );
}
