//! Slide-in navigation drawer for `plico-tree` following MyGO `ui/mobile/drawer.go` (MIT).

pub use plico::widgets::mobile::DrawerOptions;

use super::slide_panel::Slide;
use crate::{Ui, widgets::column};

const DEFAULT_WIDTH: f32 = 300.;

/// Slide a modal navigation panel in from either edge.
#[rustfmt::skip]
pub fn drawer(
    ui: &mut Ui<'_>,
    open: &mut bool,
    label: &str,
    options: DrawerOptions,
    content: impl FnOnce(&mut Ui<'_>),
) {
    let safe = ui.safe_area();
    let width = if options.width > 0. { options.width } else { DEFAULT_WIDTH }.min(ui.viewport_width().max(1.));
    let end = options.end;
    Slide::drawer(width, end).show(ui, open, label, |ui| {
        column().size_full().padding_top(safe.top).padding_bottom(safe.bottom)
            .padding_left(if end { 0. } else { safe.left }).padding_right(if end { safe.right } else { 0. })
            .show(ui, content);
    });
}
