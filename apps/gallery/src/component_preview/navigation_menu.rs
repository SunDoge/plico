//! Select a destination in a navigation list.
//! @family Navigation

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value("Overview", |selected, ui| {
        column().width(224.).gap(6.).show(ui, |ui| {
            for name in ["Overview", "Tasks", "Settings"] {
                if navigation_entry(name, *selected == name).key(name).child(text(name).semantic_hidden()).show(ui)
                    .clicked()
                {
                    ui.set_if_changed(selected, name);
                }
            }
        });
    });
}
