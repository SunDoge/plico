//! Legacy fixtures still used by media backends and Sakuga regression tests.

use plico::prelude::*;

use crate::{component_preview::ComponentPreview, sakuga};

mod video;

impl ComponentPreview {
    pub fn show_legacy(self, ui: &mut UiContext<'_>) {
        show(self.slug(), ui);
    }
}

#[component]
pub(super) fn show(slug: &str, ui: &mut UiContext<'_>) {
    let preview = match slug {
        "checkbox--sakuga-slash" => sakuga::checkbox_demo,
        "progress--sakuga-storm" => sakuga::storm_progress,
        "tooltip--sakuga-speech" => sakuga::speech_tooltip,
        "video" => video::preview,
        _ => return,
    };
    column(ui)
        .width_percent(100.)
        .height_percent(100.)
        .padding(16)
        .align(Align::Center)
        .justify(Justify::Center)
        .background(Color::Surface)
        .children(preview);
}
