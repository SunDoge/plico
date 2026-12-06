use plico::widgets::{ClothMotion, ClothSurface};

use crate::{
    Ui,
    widgets::{box_, column, shader},
};

/// Declare a clipped sheet and deform its content with the shared cloth shader.
#[track_caller]
#[rustfmt::skip]
pub fn cloth_surface(
    ui: &mut Ui<'_>,
    surface: ClothSurface,
    motion: &ClothMotion,
    content: impl FnOnce(&mut Ui<'_>),
) -> Result<(), String> {
    let Some(render) = surface.render(motion, ui.theme()) else {
        return Ok(());
    };
    let [stage_width, stage_height] = render.stage;
    let [width, height] = render.sheet;
    box_().size_full().with(ui, |ui| {
        column().absolute((stage_width - width) * 0.5, (stage_height - height) * 0.5).size(width, height).clip(true)
            .show(ui, content);
        shader(&ClothSurface::shader()).absolute(0., 0.).size(stage_width, stage_height).values(&render.values)
            .show(ui)
    }).inner
}
