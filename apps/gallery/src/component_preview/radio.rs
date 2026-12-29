use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(1, |selected, ui| {
        radio_group(selected, &["Small", "Medium", "Large"]).aria_label("Size").show(ui);
    });
}
