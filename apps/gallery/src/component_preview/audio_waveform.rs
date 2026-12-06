//! Inspect the amplitude range of a short stereo sound at different time resolutions.
//! @family Charts
use plico::drawing::{BezPath, Drawing};
use plico_tree::prelude::*;

use crate::charts::audio::{FRAMES, GROUPS, peaks};

fn paint(index: &usize, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    let width = f64::from(frame.size.width);
    let step = width * GROUPS[*index] as f64 / f64::from(FRAMES);
    let half = f64::from(frame.size.height) * 0.5;
    let mut path = BezPath::new();
    for (i, peak) in peaks(*index).iter().enumerate() {
        let left = i as f64 * step;
        let right = (left + step).min(width);
        let x = (left + right) * 0.5;
        path.move_to((x, half * (1. - f64::from(peak.max))));
        path.line_to((x, half * (1. - f64::from(peak.min))));
    }
    drawing.stroke(path, Color::Accent, (step * 0.75).clamp(1., 8.));
    false
}

pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || 0,
        |index, ui| {
            column().width_full().gap(8.).show(ui, |ui| {
                segmented(index, &["8 ms", "32 ms", "128 ms"])
                    .aria_label("Waveform resolution")
                    .show(ui);
                column()
                    .width_full()
                    .height(140.)
                    .group("Stereo amplitude waveform")
                    .show(ui, |ui| {
                        canvas(*index, paint)
                            .size_full()
                            .clip(true)
                            .background(Color::Panel)
                            .show(ui);
                    });
                text_fmt(format_args!(
                    "Stereo · 2 s · {} peak groups",
                    peaks(*index).len()
                ))
                .show(ui);
            });
        },
    );
}
