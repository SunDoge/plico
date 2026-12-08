use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "Plico".to_owned(),
        |project, ui| {
            text_input("Project name", project).width(220.).show(ui);
        },
    );
}
