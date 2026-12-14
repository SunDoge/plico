use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || None,
        |binding, ui| {
            column().width(260.).gap(10.).show(ui, |ui| {
                text("Command palette").show(ui);
                shortcut_recorder("Record shortcut", binding).show(ui);
                text("Esc to cancel, Delete to clear").show(ui);
            });
        },
    );
}
