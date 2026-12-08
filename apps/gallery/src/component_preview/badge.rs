use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    row()
        .gap(8.)
        .wrap(true)
        .justify(Justify::Center)
        .show(ui, |ui| {
            badge("Draft", Tone::Neutral).show(ui);
            badge("Synced", Tone::Success).show(ui);
            badge("Review", Tone::Warning).show(ui);
        });
}
