//! Compare a uniform backdrop blur with a progressive scroll-edge blur.
//! @family Materials

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    column().size(248., 150.).clip(true).radius(12.).background(Color::Panel).show(ui, |ui| {
        for index in 0..7 {
            let color = if index % 2 == 0 { Color::Accent } else { Color::Surface };
            box_().key(index).absolute(index as f32 * 36., 0.).size(36., 150.).background(color).show(ui);
        }
        backdrop_blur(BackdropBlur::default()).absolute(20., 20.).size(90., 110.).radius(8.).show(ui)
            .expect("valid backdrop blur WGSL");
        scroll_edge(ScrollEdgeSide::Top, BackdropBlur::default()).absolute(138., 20.).size(90., 110.).radius(8.)
            .show(ui).expect("valid backdrop blur WGSL");
    });
}
