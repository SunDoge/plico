use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    column().width_full().max_width(360.).show(ui, |ui| {
        alert(
            ui,
            Tone::Warning,
            "Storage is nearly full",
            "Free up space to continue uploading.",
        );
    });
}
