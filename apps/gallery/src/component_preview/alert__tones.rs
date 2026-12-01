//! Compare different alert tones with the same layout.
//! @name Tones

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx).width_percent(100.).max_width(px(360.)).gap(8) + |cx| {
        alert(cx, "Saved", "Your changes are ready.", Tone::Success);
        alert(cx, "Storage", "You are near your limit.", Tone::Warning);
        alert(cx, "Sync failed", "Check the connection and retry.", Tone::Danger);
    };
}
