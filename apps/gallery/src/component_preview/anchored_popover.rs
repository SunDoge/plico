//! Popover attached to points of its trigger, with viewport-aware flipping.
//! @family Overlays
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, true),
        |(open, reminders), ui| {
            column().size_full().padding(12.).align(Align::Center).justify(Justify::End).show(ui, |ui| {
                let closed =
                    anchored_popover("Review settings", open).width(220.).show(ui, |ui| {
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
        },
    );
}
