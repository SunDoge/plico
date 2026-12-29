//! Individually linked native progress primitives for script-defined controls.
use plico_tree::{prelude::*, widgets};

use crate::tyle_widget;

#[tyle_widget(factory = with_progress_bar)]
fn progress_bar(ui: &mut Ui, label: &str, fraction: f32, fill: u32, track: u32) {
    widgets::progress_bar(label, fraction)
        .colors(Color::Rgba(fill), Color::Rgba(track))
        .show(ui);
}

#[tyle_widget(factory = with_progress_ring)]
fn progress_ring(
    ui: &mut Ui,
    label: &str,
    fraction: f32,
    size: f32,
    stroke: f32,
    fill: u32,
    track: u32,
) {
    widgets::progress_ring(fraction, size)
        .label(label)
        .stroke(stroke)
        .colors(Color::Rgba(fill), Color::Rgba(track))
        .show(ui);
}
