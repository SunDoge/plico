//! Color selection controls.

use crate::{
    fmt,
    style::{Align, Color},
    ui::Ui,
    widgets::{box_, button_base, column, row, slider, spacer},
};

/// Compact color swatch preview.
#[track_caller]
#[rustfmt::skip]
pub fn color_well(ui: &mut Ui<'_>, rgb: u32, size: f32) {
    ui.scope(|ui| {
        box_().width(size).height(size).radius(6.).background(Color::Literal(rgb & 0x00ff_ffff))
            .border(1., Color::Border).show(ui);
    });
}

/// Interactive RGB color picker with preset swatches and channel sliders; returns `true` if changed.
#[track_caller]
#[rustfmt::skip]
pub fn color_picker(ui: &mut Ui<'_>, rgb: &mut u32) -> bool {
    const PRESETS: [u32; 6] = [0x3b82f6, 0x22c55e, 0xf59e0b, 0xef4444, 0xa855f7, 0x14b8a6];
    let before = *rgb & 0x00ff_ffff;
    let mut r = f64::from((before >> 16) & 0xff);
    let mut g = f64::from((before >> 8) & 0xff);
    let mut b = f64::from(before & 0xff);
    ui.scope(|ui| {
        column().width(260.).padding(12.).gap(10.).radius(10.).background(Color::Panel).border(1., Color::Border)
            .show(ui, |ui| {
                row().width_full().gap(10.).align(Align::Center).show(ui, |ui| {
                    color_well(ui, before, 32.);
                    fmt!("#{before:06X}").font_size(14.).weight(650).show(ui);
                    spacer().show(ui);
                });
                slider("Red", &mut r, 0. ..=255.).width_full().show(ui);
                slider("Green", &mut g, 0. ..=255.).width_full().show(ui);
                slider("Blue", &mut b, 0. ..=255.).width_full().show(ui);
                let mut next =
                    ((r.round() as u32) << 16) | ((g.round() as u32) << 8) | (b.round() as u32);
                row().width_full().gap(6.).show(ui, |ui| {
                    for &preset in &PRESETS {
                        if button_base(format!("#{preset:06X}")).key(preset).width(24.).height(24.).radius(6.)
                            .background(Color::Literal(preset))
                            .border(if next == preset { 2. } else { 1. }, Color::Foreground).show_children(ui, |_| {})
                            .clicked()
                        {
                            next = preset;
                        }
                    }
                });
                *rgb = next;
            });
    });
    (*rgb & 0x00ff_ffff) != before
}
