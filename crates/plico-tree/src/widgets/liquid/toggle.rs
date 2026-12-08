//! The switch's indicator drag and lens follow the Liquid Glass UI switch.

use plico::BoxShadow;

use super::spring;
use crate::{
    Align, Color, Elevation, LiquidGlass, Ui,
    widgets::{
        DragEnd, box_, checkbox_base, column, drag_area, glass_surface::paint_glass, icon, row,
        text,
    },
};

const HEIGHT: f32 = 28.;
const UNIT: f32 = HEIGHT / 60.;
const WIDTH: f32 = 137. * UNIT;
const TRAVEL: f32 = 47. * UNIT;

#[derive(Default)]
struct Grab {
    delta: f32,
    on_indicator: bool,
    dragged: bool,
}

/// A glass switch with pointer and keyboard activation and an indicator drag.

pub fn glass_switch(ui: &mut Ui<'_>, label: &str, checked: &mut bool) {
    show(ui, label, None, checked);
}

/// Glass switch with a second, muted line of text.

pub fn glass_switch_with_description(
    ui: &mut Ui<'_>,
    label: &str,
    description: &str,
    checked: &mut bool,
) {
    show(ui, label, Some(description), checked);
}

#[rustfmt::skip]
fn show(ui: &mut Ui<'_>, label: &str, description: Option<&str>, checked: &mut bool) {
    drag_area(label).with_switch_state(*checked).radius(6.).show_with_response(ui, |ui, response| {
        ui.local(Grab::default, |grab, ui| {
            if response.started.is_some() {
                *grab = Grab::default();
                grab.on_indicator = ui.tree.rect_of(ui.parent).zip(ui.pointer_position())
                    .is_some_and(|(rect, pointer)| {
                    (0. ..=f64::from(WIDTH)).contains(&(pointer.x - response.delta.0 - rect.x0))
                });
            }
            grab.delta += response.delta.0 as f32;
            grab.dragged |= grab.on_indicator && grab.delta.abs() >= 3.;
            let dragged = grab.dragged;
            let before = *checked;
            let mut position = f32::from(before);
            if dragged && (response.pressed || response.ended == Some(DragEnd::Released)) {
                position = (position + grab.delta / TRAVEL).clamp(0., 1.);
            }
            if response.ended == Some(DragEnd::Released) && dragged {
                *checked = position > 0.5;
            } else if response.clicked
                || response.ended == Some(DragEnd::Released)
                    && grab.on_indicator
                    && grab.delta != 0.
                    && !dragged
                    && ui.tree.rect_of(ui.parent).zip(ui.pointer_position())
                        .is_some_and(|(rect, pointer)| rect.contains(pointer))
            {
                *checked = !before;
                position = f32::from(*checked);
            }
            if !response.pressed {
                *grab = Grab::default();
            }
            if *checked != before {
                ui.request_rebuild();
            }

            let following = response.pressed && dragged;
            let on = ui.animate_to(position, if following { spring(40., 1.) } else { spring(15., 0.7) });
            let held = response.pressed && grab.on_indicator
                || !following && (on - position).abs() > 0.08;
            let press = ui.animate_to(f32::from(held), spring(16., 0.6));
            row().align(Align::Center).gap(12.).show(ui, |ui| {
                indicator(ui, on, press);
                column().show(ui, |ui| {
                    text(label).font_size(13.).weight(500).semantic_hidden().show(ui);
                    if let Some(description) = description {
                        text(description).font_size(12.).color(Color::Muted).show(ui);
                    }
                });
            });
        });
    });
}

#[rustfmt::skip]
fn indicator(ui: &mut Ui<'_>, position: f32, phase: f32) {
    let dark = ui.theme().surface & 255 < 128;
    let track = Color::Literal(if dark { 0x34353b } else { 0xc6c5c9 });
    row().size(WIDTH, HEIGHT).radius(HEIGHT * 0.5).background(track).show(ui, |ui| {
        box_().absolute(0., 0.).size_full().radius(HEIGHT * 0.5).background(
            ui.theme().with_alpha(Color::Literal(0x3291ff), position.clamp(0., 1.))).show(ui);
        let rest_h = 51. * UNIT;
        let rest_w = 81. * UNIT;
        let pad = (HEIGHT - rest_h) * 0.5;
        let zoom = 1. + 0.55 * phase.clamp(-0.12, 1.15);
        let w = rest_w * zoom;
        let h = rest_h * zoom;
        let x = pad + position * TRAVEL + (rest_w - w) * 0.5;
        let press = phase.clamp(0., 1.);
        let scale = 51. * 1.55 / 120.;
        let radius = (h * 0.5 - UNIT).max(0.);
        let bend = (6. * scale + (26. - 6. * scale) * press) * (0.06 + 0.94 * press) * UNIT;
        let material = LiquidGlass {
            tint: Color::Literal(0xffffff),
            tint_opacity: 1. - press,
            bevel: (51. * 0.42 + (62. * scale - 51. * 0.42) * press) * UNIT,
            rim: 0.55 * (0.04 + 0.96 * press),
            fallback: Color::Literal(0xffffff),
            ..LiquidGlass::lens()
        };
        row().absolute(x, (HEIGHT - h) * 0.5).size(w, h).radius(radius).corner_smoothing(0.).elevation(Elevation {
            contact: Some(BoxShadow {
                offset_x: 0.,
                offset_y: (11. + 11. * press) * scale * UNIT,
                blur: (20.4 + 13.6 * press) * scale * UNIT,
                spread: 0.,
                opacity: 0.12 * (0.55 + 0.45 * press) * press,
                color: Color::Literal(0x000000),
            }),
            ambient: None,
        }).show(ui, |ui| {
            paint_glass(ui, material, radius, 0., |ui, glass| {
                glass.control_lens_shader_surface(ui.theme(), radius, bend)
            }).expect("valid glass switch shader");
        });
    });
}

/// Glass checkbox with a continuous square indicator.

pub fn glass_checkbox(ui: &mut Ui<'_>, label: &str, checked: &mut bool) {
    checkbox(ui, label, checked, 6.6);
}

/// Circular glass checkbox with the same interactions.

pub fn glass_checkbox_circle(ui: &mut Ui<'_>, label: &str, checked: &mut bool) {
    checkbox(ui, label, checked, 11.);
}

#[rustfmt::skip]
fn checkbox(ui: &mut Ui<'_>, label: &str, checked: &mut bool, radius: f32) {
    const SIZE: f32 = 22.;
    let response = checkbox_base(label, *checked).height(SIZE).gap(12.).align(Align::Center).track_press()
        .show_children(ui, |ui| {
            let pressed = ui.current_pressed()
                && ui.tree.rect_of(ui.parent).zip(ui.pointer_position()).is_some_and(|(rect, pointer)| {
                    (0. ..=f64::from(SIZE)).contains(&(pointer.x - rect.x0))
                });
            let phase = ui.animate_to(f32::from(pressed), spring(16., 0.6));
            let on = ui.animate_to(f32::from(*checked), spring(18., 1.)).clamp(0., 1.);
            let dark = ui.theme().surface & 255 < 128;
            let track = ui.theme().with_alpha(if dark { Color::Literal(0xffffff) } else { Color::Literal(0) },
                if dark { 0.06 } else { 0.055 });
            row().size(SIZE, SIZE).radius(radius).corner_smoothing(0.).background(track).justify(crate::Justify::Center)
                .align(Align::Center).show(ui, |ui| {
                    box_().absolute(0., 0.).size_full().radius(radius).corner_smoothing(0.)
                        .background(ui.theme().with_alpha(Color::Literal(0x3291ff), on)).show(ui);
                    let glyph = ui.theme().with_alpha(Color::Literal(0xffffff), on);
                    icon(&plico::icons::CHECK).size(13., 13.).color(glyph).show(ui);
                    if !ui.display_preferences().reduce_transparency {
                        let press = phase.clamp(0., 1.);
                        let cap = SIZE * 1.2 * (1. + 0.18 * phase.clamp(-0.12, 1.15));
                        let offset = (SIZE - cap) * 0.5;
                        let radius = radius * cap / SIZE;
                        let material = LiquidGlass {
                            tint_opacity: 0.,
                            bevel: (120. * 0.42 + (62. * 1.18 - 120. * 0.42) * press) * SIZE / 100.,
                            rim: 0.55,
                            ..LiquidGlass::lens()
                        };
                        box_().absolute(offset, offset).size(cap, cap).with(ui, |ui| {
                            let bend = 37. * 1.18 * (0.55 + 0.45 * press) * SIZE / 100.;
                            paint_glass(ui, material, radius, 0., |ui, glass| {
                                glass.control_lens_shader_surface(ui.theme(), radius, bend)
                            }).expect("valid glass checkbox shader");
                        });
                    }
                });
            text(label).font_size(13.).weight(500).semantic_hidden().show(ui);
        });
    if response.clicked() {
        *checked = !*checked;
        ui.request_rebuild();
    }
}
