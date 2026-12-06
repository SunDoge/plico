//! High-level composed controls built purely out of owned builders (zero extra `Widget` kinds!).

use crate::{
    style::{Align, Color},
    ui::Ui,
    widgets::{box_, button, button_base, column, row, text},
};

/// Render a compact pill badge.
#[track_caller]
#[rustfmt::skip]
pub fn badge(ui: &mut Ui<'_>, label: &str) {
    ui.scope(|ui| {
        row().padding_x(8.).padding_y(3.).radius(999.).background(Color::Selection).show(ui, |ui| {
            text(label).font_size(12.).weight(600).color(Color::Accent).show(ui);
        });
    });
}

/// Render a labeled horizontal progress bar (`0.0..=1.0`).
#[track_caller]
#[rustfmt::skip]
pub fn progress(ui: &mut Ui<'_>, label: &str, value: f32) {
    let clamped = if value.is_finite() { value.clamp(0., 1.) } else { 0. };
    ui.scope(|ui| {
        column().width_full().gap(6.).show(ui, |ui| {
            row().width_full().align(Align::Center).show(ui, |ui| {
                text(label).font_size(13.).grow(1.).show(ui);
                crate::fmt!("{:.0}%", clamped * 100.).font_size(12.).color(Color::Muted).show(ui);
            });
            box_().width_full().height(6.).radius(3.).background(Color::Border).clip(true)
                .with(ui, |ui| {
                box_().width_percent(clamped * 100.).height_full().radius(3.)
                    .background(Color::Accent).show(ui);
            });
        });
    });
}

/// Render a segmented control (mutates `*selected` on click, returns whether changed).
#[track_caller]
#[rustfmt::skip]
pub fn segmented(ui: &mut Ui<'_>, selected: &mut usize, labels: &[&str]) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        row().padding(3.).gap(2.).radius(8.).background(Color::Panel).border(1., Color::Border)
            .show(ui, |ui| {
            for (i, &label) in labels.iter().enumerate() {
                let active = *selected == i;
                if button_base(label).key(i).padding_x(12.).padding_y(5.).radius(6.)
                    .background(if active { Color::Accent } else { Color::Panel })
                    .hover_background(if active { Color::AccentHover } else { Color::ControlHover })
                    .show_children(ui, |ui| {
                    text(label).font_size(13.).weight(if active { 600 } else { 500 })
                        .color(if active { Color::OnAccent } else { Color::Foreground }).show(ui);
                }).clicked() {
                    if *selected != i {
                        *selected = i;
                        changed = true;
                    }
                }
            }
        });
    });
    changed
}

/// Render a collapsible disclosure section.
#[track_caller]
#[rustfmt::skip]
pub fn collapsible<R>(
    ui: &mut Ui<'_>,
    title: &str,
    open: &mut bool,
    body: impl FnOnce(&mut Ui<'_>) -> R,
) -> Option<R> {
    ui.scope(|ui| {
        let mut inner = None;
        column().width_full().gap(6.).show(ui, |ui| {
            let prefix = if *open { "▾ " } else { "▸ " };
            if button(format!("{prefix}{title}")).ghost().show(ui).clicked() {
                *open = !*open;
            }
            if *open {
                inner = Some(
                    column().width_full().padding_left(16.).gap(8.).show(ui, body).inner,
                );
            }
        });
        inner
    })
}
