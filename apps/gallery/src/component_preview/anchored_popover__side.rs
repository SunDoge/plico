//! Logical side attachment with flipping on narrow viewports.
//! @name Side attachment
use plico::{AttachmentPoint, Direction};
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, false, true),
        |(open, rtl, reminders), ui| {
            column().size_full().padding(12.).gap(12.).align(Align::End).justify(Justify::Center).show(ui, |ui| {
                switch("Right to left", rtl).show(ui);
                let direction = if *rtl { Direction::Rtl } else { Direction::Ltr };
                ui.provide(direction, |ui| {
                    let closed = anchored_popover("Review settings", open).width(220.)
                        .attachment(AttachmentPoint::TopEnd, AttachmentPoint::TopStart).show(ui, |ui| {
                            column().gap(8.).show(ui, |ui| {
                                switch("Review reminders", reminders).show(ui);
                                button("Done").show(ui).clicked()
                            }).inner
                        });
                    if closed == Some(true) {
                        *open = false;
                        ui.request_rebuild();
                    }
                });
            });
        },
    );
}
