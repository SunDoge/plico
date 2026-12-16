//! A single spring path for real input and scripted clear-button pulses.

use std::time::Duration;

use plico::SvgAsset;

use super::{ClearButtonResponse, PRESS_SPRING, spring};
use crate::{
    Align, Justify, LiquidGlass, Ui,
    widgets::{button_base, glass_surface::paint_glass, icon, row, text},
};

const HEIGHT: f32 = 64.;

/// Large clear glass button with leading icon.
pub fn clear_button(ui: &mut Ui<'_>, label: &str, glyph: &SvgAsset) -> bool {
    clear_button_with_pulse(ui, label, glyph, None).clicked
}

/// Animate a scripted press without focusing or activating the button.
#[rustfmt::skip]
pub fn clear_button_with_pulse(
    ui: &mut Ui<'_>,
    label: &str,
    glyph: &SvgAsset,
    token: Option<u64>,
) -> ClearButtonResponse {
    row().height(HEIGHT).show(ui, |ui| {
        ui.local(ClearInteraction::default, |interaction, ui| {
            let now = ui.now();
            let reduced = ui.display_preferences().reduce_motion;
            if token != interaction.token {
                interaction.token = token;
                interaction.release =
                    (token.is_some() && !reduced).then(|| now + Duration::from_millis(160));
            }
            let pulse_finished = interaction.release.is_some_and(|deadline| now >= deadline);
            if pulse_finished || reduced {
                interaction.release = None;
            }
            if let Some(deadline) = interaction.release {
                ui.request_rebuild_at(deadline);
            }
            let pulse = interaction.release.is_some();
            let response = button_base(label).height(HEIGHT).radius(32.).padding_x(32.).align(Align::Center)
                .justify(Justify::Center).track_hover().track_press().show_children(ui, |ui| {
                    let width = ui.tree.rect_of(ui.parent).map_or(128., |bounds| bounds.width() as f32);
                    let max_growth = 12. / width.max(1.);
                    let hover = !reduced && (pulse || ui.tree.hovered == Some(ui.parent));
                    let down = !reduced && (pulse || ui.current_pressed());
                    let press = ui.animate_to(f32::from(down), PRESS_SPRING);
                    let x = ui.animate_to(f32::from(hover), spring(17., 0.42));
                    let y = ui.animate_to(f32::from(hover), spring(12., 0.34));
                    let target: f32 = if down { 0.08 } else { 0.04 * f32::from(hover) };
                    let scale = 1. + ui.animate_to(target.min(max_growth), PRESS_SPRING);
                    let press_growth =
                        0.5 * 0.08_f32.min(max_growth) * press.clamp(-0.12, 1.15);
                    let hover_growth = 0.08 * HEIGHT;
                    let growth = [
                        width * press_growth + hover_growth * x,
                        HEIGHT * press_growth + hover_growth * y,
                    ];
                    paint_glass(ui, LiquidGlass::regular(), 32., 0., |ui, glass| {
                        glass.clear_button_shader_surface(ui.theme(), 32., growth, press)
                    }).expect("valid clear button shader");
                    row().gap(10.).align(Align::Center).scale(scale).show(ui, |ui| {
                        icon(glyph).size(20., 20.).show(ui);
                        text(label).wrap(false).font_size(18.).weight(600).semantic_hidden().show(ui);
                    });
                }).response;
            ClearButtonResponse {
                clicked: response.clicked(),
                pulse_finished,
            }
        })
    }).inner
}

#[derive(Default)]
struct ClearInteraction {
    token: Option<u64>,
    release: Option<Duration>,
}
