use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(false, |checked, ui| {
        checkbox("Accept the terms", checked).show(ui);
    });
}
