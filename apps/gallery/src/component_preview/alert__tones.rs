//! Compare different alert tones with the same layout.
//! @name Tones

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    column()
        .width_full()
        .max_width(360.)
        .gap(8.)
        .show(ui, |ui| {
            alert(ui, Tone::Success, "Saved", "Your changes are ready.");
            alert(ui, Tone::Warning, "Storage", "You are near your limit.");
            alert(
                ui,
                Tone::Danger,
                "Sync failed",
                "Check the connection and retry.",
            );
        });
}
