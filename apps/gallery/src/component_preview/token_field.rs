use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || vec!["Design".to_owned()],
        |tags, ui| {
            token_field("Tags", tags, &["Design", "Docs", "Release"]).placeholder("Add a tag…").width(244.).show(ui);
        },
    );
}
