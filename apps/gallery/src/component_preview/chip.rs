use plico_tree::prelude::*;

#[plico_tree::component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || true,
        |active, ui| {
            if chip("Release notes", *active).show(ui) {
                *active = !*active;
                ui.request_rebuild();
            }
        },
    );
}
