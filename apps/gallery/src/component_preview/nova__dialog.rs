//! Open a confirmation dialog. Cancel, press Escape or confirm the change.

use plico_shadcn::{self as shadcn, TextRole};
use plico_tree::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value((false, false), |(open, archived), ui| {
        if *archived {
            shadcn::button("Restore project").on_click(|| *archived = false).show(ui);
        } else {
            shadcn::button("Archive project").primary().on_click(|| *open = true).show(ui);
        }
        let result = shadcn::dialog("Archive project", *open).width(320.).show(ui, |ui| {
            TextRole::Headline.text("Archive this project?").show(ui);
            TextRole::Body.text("You can restore it later.").color(Color::Muted).show(ui);
            row().width_full().justify(Justify::End).gap(8.).show(ui, |ui| {
                let cancel = shadcn::button("Cancel").show(ui).clicked();
                let confirm = shadcn::button("Archive").primary().show(ui).clicked();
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
    });
}
