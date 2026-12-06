//! High-level composed controls built purely out of owned builders (zero extra `Widget` kinds!).

use crate::{
    ui::Ui,
    widgets::{button, column},
};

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
