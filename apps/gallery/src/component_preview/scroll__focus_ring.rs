//! Tab between buttons to reveal their focus rings at the scroll viewport edges.
//! @name Keyboard focus

// MyGO ui/focus_reveal_test.go (2b2ff53d, MIT).
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    scroll().aria_label("Commands").size(240., 152.).background(Color::Panel).show(ui, |ui| {
        column().width_full().padding(12.).gap(10.).show(ui, |ui| {
            for label in [
                "New",
                "Open",
                "Save",
                "Duplicate",
                "Rename",
                "Archive",
                "Export",
                "Close",
            ] {
                button(label).key(label).focus_ring_offset(3.).focus_ring_color(Color::Info).show(ui);
            }
        });
    });
}
