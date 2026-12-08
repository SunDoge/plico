//! Switch photos inside the same rounded frame.
//! @name Crossfade
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    static SHORE: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../../framebank/assets/shore.jpg"));
    static RIDGE: plico::ImageAsset =
        plico::ImageAsset::new(include_bytes!("../../../framebank/assets/ridge.jpg"));
    ui.local(
        || 0,
        |selected, ui| {
            column().gap(12.).align(Align::Center).show(ui, |ui| {
                segmented(selected, &["Shore", "Ridge"]).aria_label("Photo").show(ui);
                let (photo, name) = if *selected == 0 { (&SHORE, "Shore") } else { (&RIDGE, "Ridge") };
                image(photo).size(218., 158.).cover(true).radius(10.).aria_label(name).content_transition().show(ui);
            });
        },
    );
}
