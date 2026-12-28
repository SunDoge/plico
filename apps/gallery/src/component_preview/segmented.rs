use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(0, |selected, ui| {
        segmented(selected, &["Day", "Week", "Month"]).aria_label("Period").show(ui);
    });
}
