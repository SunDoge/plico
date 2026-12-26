//! Open a confirmation dialog. Cancel, press Escape or confirm the change.

use plico_tree::prelude::*;
use plico_ui::nova::{self, TextRole};

#[component]
#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, false),
        |(open, archived), ui| {
            if *archived {
                nova::button("Restore project").show(ui).on_click(ui, || *archived = false);
            } else {
                nova::button("Archive project").primary().show(ui).on_click(ui, || *open = true);
            }
            let result = nova::dialog("Archive project", *open).width(320.).show(ui, |ui| {
                TextRole::Headline.text("Archive this project?").show(ui);
                TextRole::Body.text("You can restore it later.").color(Color::Muted).show(ui);
                row().width_full().justify(Justify::End).gap(8.).show(ui, |ui| {
                    let cancel = nova::button("Cancel").show(ui).clicked();
                    let confirm = nova::button("Archive").primary().show(ui).clicked();
                    if cancel || confirm {
                        *archived = confirm;
                        *open = false;
                        ui.request_rebuild();
                    }
                });
            });
            if result.dismissed() {
                *open = false;
                ui.request_rebuild();
            }
        },
    );
}
