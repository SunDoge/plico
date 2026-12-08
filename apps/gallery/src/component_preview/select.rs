use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    let options = [
        SelectOption::new("stable", 0, "Stable"),
        SelectOption::new("beta", 1, "Beta"),
        SelectOption::new("nightly", 2, "Nightly"),
    ];
    ui.local(
        || 0,
        |selected, ui| {
            select("Release channel", selected, &options)
                .width(190.)
                .show(ui);
        },
    );
}
