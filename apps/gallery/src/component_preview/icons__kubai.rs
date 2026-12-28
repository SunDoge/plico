//! Hover a folder to play the Line, Duotone or Layered motion.
//! @name Kubai Icons

use plico_kubai::{duotone, icon as kubai, layered, line};
use plico_tree::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    control_row(24.).show(ui, |ui| {
        let blue = Color::Literal(0x3478ff);
        kubai(line::folder()).color(blue).square(40.).aria_label("Line folder").show(ui);
        kubai(duotone::folder()).color(blue).square(40.).aria_label("Duotone folder").show(ui);
        kubai(layered::folder()).color(blue).square(40.).aria_label("Layered folder").show(ui);
    });
}
