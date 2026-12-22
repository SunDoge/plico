//! Individually linked native progress primitives for script-defined controls.
use plico_tree::{prelude::*, widgets};

use crate::{NativeComponents, ScriptError, tyle_widget};

impl NativeComponents {
    /// Expose `progress_bar(label, fraction, fill, track).show()` to this view.
    /// A negative fraction selects indeterminate mode. Colors are 0xRRGGBBAA.
    pub fn with_progress_bar(mut self) -> Result<Self, ScriptError> {
        progress_bar::register(&mut self)?;
        Ok(self)
    }

    /// Expose `progress_ring(label, fraction, size, stroke, fill, track).show()`.
    /// Size and stroke are logical pixels. Colors are 0xRRGGBBAA.
    pub fn with_progress_ring(mut self) -> Result<Self, ScriptError> {
        progress_ring::register(&mut self)?;
        Ok(self)
    }
}

#[tyle_widget]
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

#[tyle_widget]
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
