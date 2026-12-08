use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0,
        |selected, ui| {
            segmented(selected, &["Day", "Week", "Month"])
                .aria_label("Period")
                .show(ui);
        },
    );
}
