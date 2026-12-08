//! Right-click the target or press Shift+F10 to open a Plico context menu.
//! @family Overlays

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |chosen, ui| {
            column().align(Align::Start).gap(8.).show(ui, |ui| {
                let items = [
                    MenuItem::new("duplicate", "Duplicate"),
                    MenuItem::new("unavailable", "Unavailable").tooltip("Select a project first.").disabled(true),
                ];
                let (_, command) = context_menu("Actions").width(160.).focusable(false).show(
                    ui,
                    column(),
                    &items,
                    |ui| {
                        button("Context menu target").width(175.).show(ui);
                    },
                );
                if command == Some("duplicate") {
                    *chosen = true;
                }
                if *chosen {
                    text("Duplicated").show(ui);
                }
            });
        },
    );
}
