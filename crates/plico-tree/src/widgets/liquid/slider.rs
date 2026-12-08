//! Liquid slider using Plico's shared control-lens shader and MyGO-style thumb grab.

use super::spring;
use crate::{
    Color, Elevation, LiquidGlass, Ui,
    widgets::{box_, glass_surface::paint_glass, row, slider},
};
use plico::BoxShadow;
use std::{ops::RangeInclusive, time::Duration};

const UNIT: f32 = 12. / 32.;
const REST_WIDTH: f32 = 132. * UNIT;
const REST_HEIGHT: f32 = 68. * UNIT;
const HEIGHT: f32 = REST_HEIGHT + 8.;

struct Motion {
    time: Duration,
    fraction: f32,
    stretch: f32,
}

impl Motion {
    fn sample(&mut self, time: Duration, fraction: f32, width: f32, reduced: bool) -> f32 {
        let dt = time.saturating_sub(self.time).as_secs_f32();
        if reduced {
            self.stretch = 0.;
        } else if dt > 0. {
            let velocity = (fraction - self.fraction) / dt * width / UNIT;
            let target = (velocity * 9e-5).clamp(-0.04, 0.04);
            self.stretch += (target - self.stretch) * (dt * 18.).min(1.);
            if self.stretch.abs() <= 0.0001 {
                self.stretch = 0.;
            }
        }
        self.time = time;
        self.fraction = fraction;
        self.stretch
    }
}

/// Glass slider with a full-length input track and a deformable thumb.

#[rustfmt::skip]
pub fn glass_slider(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    width: f32,
) -> bool {
    let width = width.max(32.);
    row().size(width, HEIGHT).show(ui, |ui| {
        let (min, max) = (*range.start(), *range.end());
        let response = slider(label, value, range).step(step).unstyled().grab_width(REST_WIDTH + 16. * UNIT)
            .size(width, HEIGHT).show(ui);
        let fraction = if max > min { ((*value - min) / (max - min)).clamp(0., 1.) as f32 } else { 0. };
        let shown = ui.animate_to(fraction, spring(30., 1.)).clamp(0., 1.);
        let pressed = ui.animate_to(f32::from(response.pressed()), spring(16., 0.6));
        let time = ui.now();
        let reduced = ui.display_preferences().reduce_motion;
        let stretch = ui.local(
            || Motion {
                time,
                fraction: shown,
                stretch: 0.,
            },
            |motion, _| motion.sample(time, shown, width, reduced),
        );
        if stretch != 0. {
            ui.request_animation_frame();
        }

        let track = if ui.theme().surface & 255 < 128 { 0x34353b } else { 0xc6c5c9 };
        row().absolute(0., (HEIGHT - 12.) * 0.5).size(width, 12.).radius(6.).clip(true)
            .background(Color::Literal(track)).show(ui, |ui| {
                if shown > 0. {
                    box_().absolute(0., 0.).size((width * shown).max(12.), 12.).radius(6.)
                        .background(Color::Literal(0x3291ff)).show(ui);
                }
            });
        thumb(ui, width, shown, pressed, stretch);
        response.changed()
    }).inner
}

#[rustfmt::skip]
fn thumb(ui: &mut Ui<'_>, track_width: f32, fraction: f32, pressed: f32, stretch: f32) {
    let clear = pressed.clamp(0., 1.);
    let phase = pressed.clamp(-0.12, 1.15);
    let width =
        ((REST_WIDTH + (245. * UNIT - REST_WIDTH) * phase) * (1. + stretch.abs())).min(track_width);
    let height = (REST_HEIGHT + (120. * UNIT - REST_HEIGHT) * phase) * (1. - 0.45 * stretch.abs());
    let inset = width * 0.5;
    let center = (fraction * track_width - 22. * UNIT * clear - 60. * UNIT * stretch).clamp(inset, track_width - inset);
    let radius = width.min(height) * 0.5;
    let glass = LiquidGlass {
        tint: Color::Literal(0xffffff),
        tint_opacity: 1. - clear,
        bevel: (68. * 0.42 + (62. - 68. * 0.42) * clear) * UNIT,
        rim: 0.55 * (0.04 + 0.96 * clear),
        fallback: Color::Literal(0xffffff),
        ..LiquidGlass::lens()
    };
    row().absolute(center - inset, (HEIGHT - height) * 0.5).size(width, height).radius(radius).elevation(Elevation {
        contact: Some(BoxShadow {
            offset_x: 0.,
            offset_y: 2. + 7. * clear,
            blur: 4. + 8. * clear,
            spread: 0.,
            opacity: 0.04 + 0.13 * clear,
            color: Color::Literal(0),
        }),
        ambient: None,
    }).show(ui, |ui| {
        let deformation = (6. + 31. * clear) * (0.06 + 0.94 * clear) * UNIT;
        paint_glass(ui, glass, radius, 0., |ui, glass| {
            glass.control_lens_shader_surface(ui.theme(), radius, deformation)
        }).expect("valid glass slider shader");
    });
}
