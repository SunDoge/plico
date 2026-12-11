//! Logical side attachment with flipping on narrow viewports.
//! @name Side attachment
use plico::{AttachmentPoint, Direction};
use plico_tree::prelude::*;

use super::support::review::review_settings;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, false, true),
        |(open, rtl, reminders), ui| {
            column().size_full().padding(12.).gap(12.).align(Align::End).justify(Justify::Center).show(ui, |ui| {
                switch("Right to left", rtl).show(ui);
                let direction = if *rtl { Direction::Rtl } else { Direction::Ltr };
                ui.provide(direction, |ui| {
                    review_settings(ui, open, reminders,
                        Some((AttachmentPoint::TopEnd, AttachmentPoint::TopStart)));
                });
            });
        },
    );
}
