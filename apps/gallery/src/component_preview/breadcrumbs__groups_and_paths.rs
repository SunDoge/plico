//! Open a folder, return to an ancestor, and manage notification subscriptions.
//! @name Groups and paths
//! @tall

// MyGO examples/gallery/main.go, controls (2b2ff53d, MIT).
use plico_tree::prelude::*;

use plico::Direction;

const PATH: [&str; 5] = ["Macintosh HD", "Users", "ada", "Documents", "Reports"];

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, [true, false, false], PATH.len() - 1),
        |(rtl, [mail, calendar, messages], depth), ui| {
            column().width_full().gap(12.).show(ui, |ui| {
                checkbox("Right to left", &mut *rtl).show(ui);
                let direction = if *rtl { Direction::Rtl } else { Direction::Ltr };
                ui.provide(direction, |ui| {
                    column().direction(direction).width_full().gap(12.).show(ui, |ui| {
                        checkbox_group(
                            ui,
                            "Notifications",
                            &mut [
                                CheckboxGroupItem::new("mail", "Mail", mail),
                                CheckboxGroupItem::new("calendar", "Calendar", calendar),
                                CheckboxGroupItem::new("messages", "Messages", messages),
                            ],
                        );
                        if let Some(parent) =
                            breadcrumbs(&PATH[..=*depth]).aria_label("Path").show(ui)
                        {
                            *depth = parent;
                            ui.request_rebuild();
                        }
                        if let Some(next) = PATH.get(*depth + 1)
                            && button(format!("Open {next}")).show(ui).clicked()
                        {
                            *depth += 1;
                            ui.request_rebuild();
                        }
                    });
                });
            });
        },
    );
}
