//! Open a dialog and dismiss it with its button or Escape.
//! @family Overlays

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || false,
        |open, ui| {
            if button("Open dialog").show(ui).clicked() {
                *open = true;
                ui.request_rebuild();
            }
            let dialog = modal("Workspace", *open).width(320.).show(ui, |ui| {
                text("Workspace").font_size(18.).weight(650).show(ui);
                text("Changes are saved locally.").show(ui);
                button("Done").primary().show(ui).clicked()
            });
            if dialog.dismissed() || dialog.inner == Some(true) {
                *open = false;
                ui.request_rebuild();
            }
        },
    );
}
