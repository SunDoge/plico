use plico_tree::prelude::*;

#[component]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let (id, _) = button("Project summary").show_id(ui);
    preview_card("Project preview", id).show(ui, |ui| {
        ui.local(
            || false,
            |pinned, ui| {
                column().gap(10.).show(ui, |ui| {
                    text("Plico").show(ui);
                    text("Retained UI for Rust").show(ui);
                    if button(if *pinned { "Unpin" } else { "Pin project" })
                        .show(ui)
                        .clicked()
                    {
                        *pinned = !*pinned;
                    }
                });
            },
        );
    });
}
