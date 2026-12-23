//! Individually linked native progress primitives for script-defined controls.
use plico_tree::{prelude::*, widgets};

use crate::tyle_widget;

#[tyle_widget(factory = with_progress_bar)]
fn progress_bar(ui: &mut Ui, label: &str, fraction: f32, fill: u32, track: u32) {
    widgets::progress_bar(
        ui,
        label,
        fraction,
        widgets::ProgressOptions {
            fill: Color::Rgba(fill),
            track: Color::Rgba(track),
            ..Default::default()
        },
    );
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
    widgets::progress_ring_named(
        ui,
        label,
        fraction,
        size,
        stroke,
        Color::Rgba(fill),
        Color::Rgba(track),
    );
}
