//! Place a reading or annotation above an inline text fragment.
//! @family Content

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    row(cx).gap(12).align(Align::End) + |cx| {
        ruby_text(cx, "Plico").annotation("PLEE-koh").font_size(24);
        ruby_text(cx, "Gallery").annotation("GAL-uh-ree").font_size(24);
    };
}
