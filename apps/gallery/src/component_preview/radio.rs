use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 1,
        |selected, ui| {
            radio_group(selected, &["Small", "Medium", "Large"])
                .aria_label("Size")
                .show(ui);
        },
    );
}
