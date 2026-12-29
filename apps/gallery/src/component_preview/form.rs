use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "Plico".to_owned(),
        |value, ui| {
            form().child(
                field("Project name").description("Shown in the workspace.")
                    .child(text_input("", value).width(220.)),
            ).show(ui);
        },
    );
}
