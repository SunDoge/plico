use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let project = ui.state(|| "Plico".to_owned());
    project.edit(|value| {
        text_input("Project name", value)
            .width(220.)
            .show(ui)
            .changed()
    });
}
