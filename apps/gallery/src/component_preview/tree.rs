//! Expand folders and select a visible tree row.
//! @family Collections

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (true, "lib.rs"),
        |(open, selected), ui| {
            let previous = (*open, *selected);
            column().width(230.).show(ui, |ui| {
                tree(ui, |ui| {
                    let root = tree_item(ui, "src", *selected == "src", Some(open), 0, |ui| {
                        for file in ["lib.rs", "widgets.rs"] {
                            ui.keyed(file, |ui| {
                                if tree_item(ui, file, *selected == file, None, 1, |_| {}).clicked() {
                                    *selected = file;
                                }
                            });
                        }
                    });
                    if root.clicked() {
                        *selected = "src";
                    }
                });
            });
            if (*open, *selected) != previous {
                ui.request_rebuild();
            }
        },
    );
}
