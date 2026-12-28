use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(false, |dialog, ui| {
        column().gap(8.).align(Align::Start).show(ui, |ui| {
            button("Export").tooltip("Exports a copy of the current project.").on_click(|| *dialog = true).show(ui);
            button("Publish").tooltip("Choose a destination to publish.").disabled(true).show(ui);
        });
        let response = modal("Export project", *dialog).show(ui, |ui| {
            column().gap(8.).align(Align::Start).show(ui, |ui| {
                button("Print").tooltip("Connect a printer first.").disabled(true).show(ui);
                button("Done").on_click(|| *dialog = false).show(ui);
            });
        });
        if response.dismissed() {
            *dialog = false;
            ui.request_rebuild();
        }
    });
}
