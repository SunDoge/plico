//! Drag or use the arrow keys to resize adjacent panes.
//! @family Layout

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 110.,
        |width, ui| {
            column().width_full().max_width(480.).show(ui, |ui| {
                split_pane(width).height(125.).reset(110.).show(
                    ui,
                    |ui| {
                        column().size_full().padding(10.).background(Color::Panel).show(ui, |ui| {
                            text("Files").show(ui);
                        });
                    },
                    |ui| {
                        column().size_full().padding(10.).show(ui, |ui| {
                            text("Editor").show(ui);
                        });
                    },
                );
            });
        },
    );
}
