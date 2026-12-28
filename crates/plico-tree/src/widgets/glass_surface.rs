use plico::materials::{GlassFace, liquid_glass_shader};

use crate::{
    Color, LiquidGlass, Ui,
    widgets::{box_, shader},
};

/// Paint a glass backdrop that fills its enclosing positioned widget.
#[rustfmt::skip]
pub fn glass_surface(
    ui: &mut Ui<'_>,
    glass: LiquidGlass,
    radius: f32,
    smoothing: f32,
) -> Result<(), String> {
    paint_glass(
        ui,
        glass,
        radius,
        GlassFace::Pane {
            smoothing,
            feedback: None,
        },
    )
}

#[rustfmt::skip]
pub(super) fn paint_glass(
    ui: &mut Ui<'_>,
    glass: LiquidGlass,
    radius: f32,
    face: GlassFace,
) -> Result<(), String> {
    let glass = glass.follow_preferences(ui.display_preferences());
    box_().absolute_fill().with(ui, |ui| {
        if !glass.enabled {
            box_().absolute_fill().radius(radius).corner_smoothing(face.smoothing()).background(glass.fallback)
                .border(1., Color::Border).show(ui);
            return Ok(());
        }
        let surface = glass.resolve_face(ui.theme(), radius, face);
        let asset = liquid_glass_shader().prefilter_backdrop(surface.blur_sigma);
        shader(&asset).absolute_fill().paint_outset(surface.outset, surface.outset).animated(surface.animated)
            .values(&surface.values).show(ui)
    }).inner
}
