use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || true,
        |enabled, ui| {
            switch("Notifications", enabled).show(ui);
        },
    );
}
