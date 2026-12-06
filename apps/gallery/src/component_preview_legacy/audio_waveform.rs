//! Inspect the amplitude range of a short stereo sound at different time resolutions.
//! @family Charts
use crate::charts::audio::{FRAMES, GROUPS, peaks};
use plico::{
    drawing::{BezPath, Drawing},
    prelude::*,
};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let resolution = cx.state(|| 0);
    let mut index = resolution.get();
    segmented_control(cx, &mut index, &["8 ms", "32 ms", "128 ms"]).label("Waveform resolution").changed();
    resolution.set(index);
    let data = peaks(index);
    column(cx).width_percent(100.).height(140.).clip(true).background(Color::Panel)
        .aria_label("Stereo amplitude waveform") + |cx|
    {
        if let Some([width, height]) = cx.layout_size() {
            let step = f64::from(width) * GROUPS[index] as f64 / f64::from(FRAMES);
            let half = f64::from(height) * 0.5;
            let mut path = BezPath::new();
            for (i, p) in data.iter().enumerate() {
                // The last group can be shorter, so use its actual time span.
                let left = i as f64 * step;
                let right = (left + step).min(f64::from(width));
                let x = (left + right) * 0.5;
                path.move_to((x, half * (1. - f64::from(p.max))));
                path.line_to((x, half * (1. - f64::from(p.min))));
            }
            let mut drawing = Drawing::default();
            drawing.stroke(path, Color::Accent, (step * 0.75).clamp(1., 8.));
            cx.draw(drawing);
        }
    };
    text!(cx, "Stereo · 2 s · {} peak groups", data.len());
}
