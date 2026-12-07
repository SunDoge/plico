//! Document commands from MyGO examples/gallery at 2b2ff53d (MIT).
//! @name Document

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (false, [false; 3], 0, false, ""),
        |(menu, styles, view, inspector, status), ui| {
            column().width_full().gap(8.).show(ui, |ui| {
                toolbar().aria_label("Document").show(ui, |ui| {
                    let options = ["New Letter", "New Report", "New Résumé"];
                    match split_button("New", menu).show(ui, &options) {
                        Some(SplitAction::Primary) => *status = "New document",
                        Some(SplitAction::Menu(index)) => *status = options[index],
                        None => {}
                    }
                    if button("Open").ghost().show(ui).clicked() {
                        *status = "Opened";
                    }
                    row().group("Style").gap(4.).show(ui, |ui| {
                        for (label, on) in ["Bold", "Italic", "Underline"].into_iter().zip(styles) {
                            ui.keyed(label, |ui| toggle_button(label, on).show(ui));
                        }
                    });
                    segmented(view, &["List", "Grid", "Columns"]).aria_label("View").show(ui);
                    spacer().show(ui);
                    toggle_button("Inspector", inspector).show(ui);
                });
                if !status.is_empty() {
                    text(*status).color(Color::Muted).show(ui);
                }
            });
        },
    );
}
