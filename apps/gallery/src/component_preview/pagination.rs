use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 1,
        |page, ui| {
            if pagination(ui, page, 5) {
                ui.request_rebuild();
            }
        },
    );
}
