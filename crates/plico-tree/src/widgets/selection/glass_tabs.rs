//! Pointer-following lens and spring constants from the original Liquid Glass tabs.

use crate::{
    Color, LiquidGlass, Ui,
    widgets::{ButtonWidget, liquid, row, shader},
};
use plico::materials::liquid_glass_shader;

const INSET: f32 = 4.;
const HEIGHT: f32 = 40.;
const GROWTH: f32 = 8.;

pub(super) struct Lens {
    position: f32,
    press: f32,
    width: f32,
    reduced_transparency: bool,
    pub(super) released: Option<usize>,
}

impl Lens {
    pub(super) fn sample(
        ui: &mut Ui<'_>,
        width: f32,
        count: usize,
        selected: Option<usize>,
    ) -> Self {
        let stride = width + INSET;
        let maximum = (count - 1) as f32 * stride;
        let mut children = ui
            .tree
            .pod(ui.parent)
            .children
            .iter()
            .filter_map(|&(_, id)| {
                let widget = ui.tree.pod(id).widget.as_deref()?;
                widget
                    .as_any()
                    .downcast_ref::<ButtonWidget>()
                    .map(|button| (id, button))
            });
        let drag = children
            .by_ref()
            .enumerate()
            .find_map(|(slot, (id, button))| button.horizontal_drag().map(|drag| (slot, id, drag)));
        let aimed = drag.map(|(slot, _, drag)| {
            (slot as f32 * stride + drag.x - width * 0.5).clamp(0., maximum)
        });
        let released = if let Some((_, id, _)) = drag.filter(|(_, _, drag)| drag.released) {
            let widget = ui
                .tree
                .pod_mut(id)
                .widget
                .as_deref_mut()
                .and_then(|widget| widget.as_any_mut().downcast_mut::<ButtonWidget>());
            if let Some(button) = widget {
                button.clear_horizontal_drag();
            }
            aimed.map(|x| (x / stride).round() as usize)
        } else {
            None
        };
        let tracking = aimed.is_some() && released.is_none();
        let held = ui
            .tree
            .pressed
            .is_some_and(|pressed| ui.tree.pod(pressed).parent == Some(ui.parent));
        let position = aimed
            .filter(|_| tracking)
            .or_else(|| released.map(|slot| slot as f32 * stride))
            .unwrap_or_else(|| selected.unwrap_or(0) as f32 * stride);
        let shown = ui.animate_to(
            position,
            if tracking {
                liquid::spring(40., 0.999)
            } else {
                liquid::spring(14., 0.75)
            },
        );
        let moving = (shown - position).abs() > width * 0.06;
        let press = ui
            .animate_to(f32::from(held || moving), liquid::spring(16., 0.6))
            .clamp(0., 1.);
        Self {
            position: shown,
            press,
            width,
            reduced_transparency: ui.display_preferences().reduce_transparency,
            released,
        }
    }

    pub(super) fn background(&self, ui: &mut Ui<'_>) {
        if self.reduced_transparency {
            row()
                .absolute(14., 43.)
                .size(self.width - 20., 2.)
                .radius(1.)
                .translate(self.position, 0.)
                .background(Color::Accent)
                .show(ui, |_| {});
        } else {
            let color = if ui.theme().surface & 255 < 128 {
                Color::Panel
            } else {
                Color::Literal(0xffffff)
            };
            row()
                .absolute(INSET, INSET)
                .size(self.width, HEIGHT)
                .radius(HEIGHT * 0.5)
                .translate(self.position, 0.)
                .background(ui.theme().with_alpha(color, 1. - self.press))
                .show(ui, |_| {});
        }
    }

    pub(super) fn overlay(&self, ui: &mut Ui<'_>) {
        if self.reduced_transparency || self.press <= 0.001 {
            return;
        }
        let grow = GROWTH * self.press;
        let radius = (HEIGHT + grow) * 0.5;
        let glass = LiquidGlass {
            bevel: 7.,
            refraction: 0.1 + 0.72 * self.press,
            rim: 0.55,
            ..LiquidGlass::lens()
        };
        let surface = glass.shader_surface(ui.theme(), radius, 0.);
        let mut values = surface.values;
        // Keep the shader's layout box fixed. The lens grows inside it.
        values[18] += GROWTH - grow;
        values[19] += (GROWTH - grow) * 0.5;
        let asset = liquid_glass_shader().prefilter_backdrop(surface.blur_sigma);
        row()
            .absolute(INSET - GROWTH, 0.)
            .size(self.width + 2. * GROWTH, HEIGHT + GROWTH)
            .translate(self.position, 0.)
            .show(ui, |ui| {
                shader(&asset)
                    .size_full()
                    .paint_outset(surface.outset, surface.outset)
                    .values(&values)
                    .show(ui)
                    .expect("valid glass tab shader");
            });
    }
}
