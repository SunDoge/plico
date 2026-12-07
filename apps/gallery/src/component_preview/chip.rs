use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || true,
        |active, ui| {
            if chip(ui, "Release notes", *active) {
                *active = !*active;
                ui.request_rebuild();
            }
        },
    );
}
