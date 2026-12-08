//! Place a reading or annotation above an inline text fragment.
//! @family Content

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    row().gap(12.).align(Align::End).show(ui, |ui| {
        ruby_text("Plico").annotation("PLEE-koh").font_size(24.).show(ui);
        ruby_text("Gallery").annotation("GAL-uh-ree").font_size(24.).show(ui);
    });
}
