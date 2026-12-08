use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |dialog, ui| {
            column().gap(8.).align(Align::Start).show(ui, |ui| {
                if button("Export").tooltip("Exports a copy of the current project.").show(ui).clicked() {
                    *dialog = true;
                }
                button("Publish").tooltip("Choose a destination to publish.").disabled(true).show(ui);
            });
            let response = modal("Export project", *dialog).show(ui, |ui| {
                column().gap(8.).align(Align::Start).show(ui, |ui| {
                    button("Print").tooltip("Connect a printer first.").disabled(true).show(ui);
                    if button("Done").show(ui).clicked() {
                        *dialog = false;
                        ui.request_rebuild();
                    }
                });
            });
            if response.dismissed() {
                *dialog = false;
                ui.request_rebuild();
            }
        },
    );
}
