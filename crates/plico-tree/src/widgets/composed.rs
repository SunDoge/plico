//! High-level composed controls built purely out of owned builders (zero extra `Widget` kinds!).

use crate::{
    style::Color,
    ui::Ui,
    widgets::{button, button_base, column, row, text},
};

/// Render a segmented control (mutates `*selected` on click, returns whether changed).
#[track_caller]
#[rustfmt::skip]
pub fn segmented(ui: &mut Ui<'_>, selected: &mut usize, labels: &[&str]) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        row().padding(3.).gap(2.).radius(8.).background(Color::Panel).border(1., Color::Border).show(ui, |ui| {
            for (i, &label) in labels.iter().enumerate() {
                let active = *selected == i;
                if button_base(label).key(i).padding_x(12.).padding_y(5.).radius(6.)
                    .background(if active { Color::Accent } else { Color::Panel })
                    .hover_background(if active { Color::AccentHover } else { Color::ControlHover })
                    .show_children(ui, |ui| {
                        text(label).font_size(13.).weight(if active { 600 } else { 500 })
                            .color(if active { Color::OnAccent } else { Color::Foreground }).show(ui);
                    }).clicked()
                    && *selected != i
                {
                    *selected = i;
                    changed = true;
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
                inner = Some(column().width_full().padding_left(16.).gap(8.).show(ui, body).inner);
            }
        });
        inner
    })
}
