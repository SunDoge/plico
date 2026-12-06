//! Compare the neutral badge with success, warning, and danger tones.
//! @name Tones

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    row()
        .gap(8.)
        .wrap(true)
        .justify(Justify::Center)
        .show(ui, |ui| {
            badge(ui, "Draft", Tone::Neutral);
            badge(ui, "Synced", Tone::Success);
            badge(ui, "Review", Tone::Warning);
            badge(ui, "Failed", Tone::Danger);
        });
}
