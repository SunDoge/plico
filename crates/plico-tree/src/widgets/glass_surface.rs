use plico::materials::liquid_glass_shader;

use crate::{
    Color, LiquidGlass, Ui,
    widgets::{box_, shader},
};

/// Paint a glass backdrop that fills its enclosing positioned widget.
#[track_caller]
#[rustfmt::skip]
pub fn glass_surface(
    ui: &mut Ui<'_>,
    glass: LiquidGlass,
    radius: f32,
    smoothing: f32,
) -> Result<(), String> {
    let glass = glass.follow_preferences(ui.display_preferences());
    box_().absolute(0., 0.).size_full().with(ui, |ui| {
        if !glass.enabled {
            box_().absolute(0., 0.).size_full().radius(radius).corner_smoothing(smoothing)
                .background(glass.fallback).border(1., Color::Border).show(ui);
            return Ok(());
        }
        let surface = glass.shader_surface(ui.theme(), radius, smoothing);
        let asset = liquid_glass_shader().prefilter_backdrop(surface.blur_sigma);
        shader(&asset).absolute(0., 0.).size_full().paint_outset(surface.outset).animated(surface.animated)
            .values(&surface.values).show(ui)
    }).inner
}
