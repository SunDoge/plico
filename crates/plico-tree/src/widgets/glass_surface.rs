use plico::materials::{GlassShaderSurface, liquid_glass_shader};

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
    paint_glass(ui, glass, radius, smoothing, |ui, glass| {
        glass.shader_surface(ui.theme(), radius, smoothing)
    })
}

#[track_caller]
pub(super) fn glass_control_surface(
    ui: &mut Ui<'_>,
    glass: LiquidGlass,
    radius: f32,
    smoothing: f32,
    [hover, press]: [f32; 2],
) -> Result<(), String> {
    paint_glass(ui, glass, radius, smoothing, |ui, glass| {
        glass.control_shader_surface(ui.theme(), radius, smoothing, hover, press)
    })
}

#[track_caller]
#[rustfmt::skip]
fn paint_glass(
    ui: &mut Ui<'_>,
    glass: LiquidGlass,
    radius: f32,
    smoothing: f32,
    resolve: impl FnOnce(&Ui<'_>, LiquidGlass) -> GlassShaderSurface,
) -> Result<(), String> {
    let glass = glass.follow_preferences(ui.display_preferences());
    box_().absolute(0., 0.).size_full().with(ui, |ui| {
        if !glass.enabled {
            box_().absolute(0., 0.).size_full().radius(radius).corner_smoothing(smoothing)
                .background(glass.fallback).border(1., Color::Border).show(ui);
            return Ok(());
        }
        let surface = resolve(ui, glass);
        let asset = liquid_glass_shader().prefilter_backdrop(surface.blur_sigma);
        shader(&asset).absolute(0., 0.).size_full().paint_outset(surface.outset).animated(surface.animated)
            .values(&surface.values).show(ui)
    }).inner
}
