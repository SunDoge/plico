use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || "Inter".to_owned(),
        |selected, ui| {
            combobox("Font", selected, &["Inter", "Instrument Sans", "IBM Plex Mono"]).show(ui);
        },
    );
}
