//! Follow upload events as they are appended to an accessible log.
//! @name Activity log
use plico_tree::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (0u32, false),
        |(completed, failed), ui| {
            column().gap(8.).max_width(360.).show(ui, |ui| {
                if button("Complete upload").show(ui).clicked() {
                    *completed = completed.saturating_add(1);
                    *failed = false;
                }
                if button("Report upload failure").show(ui).clicked() {
                    *failed = true;
                }
                if *failed {
                    alert(ui, Tone::Danger, "Upload failed", "Retry the upload.");
                }
                column().aria_log("Upload activity").gap(4.).show(ui, |ui| {
                    text("Uploads ready").show(ui);
                    for index in 1..=*completed {
                        fmt!("Upload {index} complete").key(index).show(ui);
                    }
                });
            });
        },
    );
}
