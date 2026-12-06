//! Open a modal alert and choose whether to continue.
//! @family Overlays

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, "No response"),
        |(open, selection), ui| {
            column().gap(12.).align(Align::Center).show(ui, |ui| {
                if button("Archive project").show(ui).clicked() {
                    *open = true;
                }
                match alert_dialog(ui, open, "Archive project?", "You can restore it later.",
                    &["Cancel", "Archive"].map(AlertButton::new)) {
                    Some(AlertChoice::Action(0)) => *selection = "Cancelled",
                    Some(AlertChoice::Action(1)) => *selection = "Archived",
                    _ => {}
                }
                text(*selection).show(ui);
            });
        },
    );
}
