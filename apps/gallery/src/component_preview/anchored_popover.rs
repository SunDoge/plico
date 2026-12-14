//! Popover attached to points of its trigger, with viewport-aware flipping.
//! @family Overlays
use plico_tree::prelude::*;

use super::support::review::review_settings;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, true),
        |(open, reminders), ui| {
            column().size_full().padding(12.).align(Align::Center).justify(Justify::End).show(ui, |ui| {
                review_settings(ui, open, reminders, None);
            });
        },
    );
}
