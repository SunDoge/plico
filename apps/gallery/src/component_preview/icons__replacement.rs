//! Replace a symbol about its center; reduced motion keeps the crossfade.
//! @name Replacement
use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0,
        |selected, ui| {
            column().gap(16.).align(Align::Center).show(ui, |ui| {
                segmented(selected, &["Sun", "Moon"]).aria_label("Symbol").show(ui);
                let (asset, name) = if *selected == 0 {
                    (&crate::icons::SUN, "Sun")
                } else {
                    (&crate::icons::MOON, "Moon")
                };
                icon(asset).size(64., 64.).color(Color::Foreground).aria_label(name).content_transition().show(ui);
            });
        },
    );
}
