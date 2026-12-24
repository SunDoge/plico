//! Pointer-following lens and spring constants from the original Liquid Glass tabs.

use crate::{
    Color, LiquidGlass, Ui,
    widgets::{ButtonWidget, liquid, row, shader, text},
};
use plico::materials::liquid_glass_shader;

const INSET: f32 = 4.;
const HEIGHT: f32 = 40.;
const GROWTH: f32 = 8.;

impl super::Selection<'_> {
    pub(in crate::widgets) fn show_glass(self, ui: &mut Ui<'_>, tab_width: f32) -> bool {
        let width = tab_width.max(32.);
        let contrast = if ui.theme().surface & 255 < 128 {
            0.08
        } else {
            0.05
        };
        let track = row()
            .height(HEIGHT + 2. * INSET)
            .padding(INSET)
            .gap(INSET)
            .radius(24.)
            .background(ui.theme().with_alpha(Color::Foreground, contrast));
        let mut lens = Lens {
            width,
            ..Default::default()
        };
        ui.scope(|ui| {
            self.declare(
                ui,
                track,
                &mut |item, _| {
                    item.width(width)
                        .height(HEIGHT)
                        .radius(HEIGHT * 0.5)
                        .track_horizontal_drag()
                },
                &mut |ui, label, active| {
                    text(label)
                        .font_size(14.)
                        .weight(600)
                        .ellipsis(true)
                        .semantic_hidden()
                        .color(if active {
                            Color::Foreground
                        } else {
                            Color::Muted
                        })
                        .show(ui);
                },
                false,
                Some(&mut lens),
            )
        })
    }
}

#[derive(Default)]
struct Lens {
    position: f32,
    press: f32,
    width: f32,
    reduced_transparency: bool,
    released: Option<usize>,
}

impl super::TrackDecoration for Lens {
    fn behind(&mut self, ui: &mut Ui<'_>, count: usize, selected: Option<usize>) {
        let width = self.width;
        let stride = width + INSET;
        let maximum = (count - 1) as f32 * stride;
        let mut children = ui
            .tree
            .pod(ui.parent)
            .children
            .iter()
            .filter_map(|&(_, id)| {
                let widget = ui.tree.pod(id).as_widget()?;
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
            let widget = ui.tree.pod_mut(id).widget_mut::<ButtonWidget>();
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
        self.position = shown;
        self.press = press;
        self.reduced_transparency = ui.display_preferences().reduce_transparency;
        self.released = released;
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

    fn above(&self, ui: &mut Ui<'_>) -> Option<usize> {
        if self.reduced_transparency || self.press <= 0.001 {
            return self.released;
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
        self.released
    }
}
