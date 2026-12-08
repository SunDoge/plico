use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, true),
        |(open, enabled), ui| {
            anchored_popover("Quick settings", open).show(ui, |ui| {
                switch("Notifications", enabled).show(ui);
            });
        },
    );
}
