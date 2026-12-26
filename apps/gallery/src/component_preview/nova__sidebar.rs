//! Select a destination. Each row keeps its identity when the list changes.

use plico_example_icons as icons;
use plico_tree::prelude::*;
use plico_ui::{SelectionState, nova};

#[component]
#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "Projects",
        |selected, ui| {
            nova::card().max_width(232.).padding(8.).gap(2.).show(ui, |ui| {
                for (name, glyph) in [
                    ("Projects", &icons::FOLDER),
                    ("Starred", &icons::STAR),
                    ("Archive", &icons::ARCHIVE),
                    ("Settings", &icons::SETTINGS),
                ] {
                    let state = SelectionState::new(*selected == name, true);
                    let item =
                        nova::sidebar_item(name, state, 0).key(name).show_children(ui, |ui| {
                            icon(glyph).size(16., 16.).show(ui);
                            text(name).semantic_hidden().show(ui);
                        });
                    item.response.on_click(ui, || *selected = name);
                }
            });
        },
    );
}
