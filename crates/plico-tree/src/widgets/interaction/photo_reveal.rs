//! Draw an expanding, bowed photo inside a fixed cover surface.

use plico::{ImageAsset, ImageFit};

use crate::{
    Align, Color, Justify, Length, Ui, component,
    widgets::{column, image},
};

/// Paint a photo reveal inside a bounded container. Both parameters range from
/// zero to one, and the settled pose uses ordinary image rendering.
#[component]
pub fn photo_reveal(
    ui: &mut Ui<'_>,
    photo: &ImageAsset,
    extent: f32,
    saturation: f32,
    matte: Color,
) {
    let extent = extent.clamp(0., 1.);
    let saturation = saturation.clamp(0., 1.);
    #[cfg(not(target_arch = "wasm32"))]
    if extent < 1. || saturation < 1. {
        use crate::{Position, style::resolve_color, widgets::shader};

        const REVEAL: plico::ShaderAsset =
            plico::shader_asset!("photo_reveal.wgsl").read_backdrop();
        let [r, g, b, _] = resolve_color(ui.theme(), matte).components;
        column()
            .size_full()
            .position(Position::Relative)
            .background(matte)
            .show(ui, |ui| {
                image(photo).size_full().fit(ImageFit::Cover).show(ui);
                let _ = shader(&REVEAL)
                    .absolute(0., 0.)
                    .size_full()
                    .values(&[extent, saturation, r, g, b])
                    .show(ui);
            });
        return;
    }
    column()
        .size_full()
        .align(Align::Center)
        .justify(Justify::Center)
        .background(matte)
        .show(ui, |ui| {
            image(photo)
                .width(Length::Percent(22. + 78. * extent))
                .height(Length::Percent(24. + 76. * extent))
                .fit(ImageFit::Cover)
                .grayscale(saturation < 0.5)
                .show(ui);
        });
}
