//! Select a destination in a navigation list.
//! @family Navigation

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "Overview",
        |selected, ui| {
            column().width(224.).gap(6.).show(ui, |ui| {
                for name in ["Overview", "Tasks", "Settings"] {
                    if navigation_entry(name, *selected == name).key(name).show_children(ui, |ui| {
                        text(name).semantic_hidden().show(ui);
                    }).clicked()
                        && *selected != name
                    {
                        *selected = name;
                        ui.request_rebuild();
                    }
                }
            });
        },
    );
}
