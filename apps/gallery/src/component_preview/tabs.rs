use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0,
        |page, ui| {
            column().width(250.).gap(14.).show(ui, |ui| {
                tabs(page, &["Overview", "Activity"])
                    .aria_label("Project")
                    .show(ui);
                text(["Project overview", "Recent changes"][*page])
                    .color(Color::Muted)
                    .show(ui);
            });
        },
    );
}
