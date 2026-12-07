//! Adjust hue, saturation, brightness, and opacity.
//! @family Controls
//! @tall

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || Color::Literal(0x7455ab),
        |color, ui| {
            color_picker(color).show(ui);
        },
    );
}
