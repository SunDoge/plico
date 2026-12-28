//! Replay a moving card without a discontinuity when the run is interrupted.
//! @family Motion
//! MyGO examples/gallery/main.go, “Keyframe sequences”, at 2b2ff53d (MIT).
use plico::{Keyframe, KeyframeOptions};
use plico_tree::prelude::*;

const FRAMES: [Keyframe; 4] = [
    Keyframe::new(Duration::ZERO, 0.),
    Keyframe::new(Duration::from_millis(250), 1.).easing(Easing::EaseOut),
    Keyframe::new(Duration::from_millis(650), 0.4).easing(Easing::EaseInOut),
    Keyframe::new(Duration::from_secs(1), 0.).easing(Easing::EaseInOut),
];

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local_value(0_u64, |run, ui| {
        column().width_full().max_width(360.).gap(10.).show(ui, |ui| {
            button("Replay the sequence").on_click(|| *run = run.wrapping_add(1)).show(ui);
            column().size(FULL, 220.).radius(10.).border(1., Color::Border).clip(true).show(ui, |ui| {
                let value = ui.keyframes(
                    &FRAMES,
                    KeyframeOptions {
                        run: *run,
                        ..KeyframeOptions::default()
                    },
                );
                row().absolute(40., 80.).size(160., 55.).translate(80. * value, 0.).scale(1. + 0.08 * value)
                    .background(Color::Accent).radius(8.).center().group("Moving card").child(
                    text("Four timed keyframes").font_size(12.).weight(700).color(Color::OnAccent),
                ).show(ui);
            });
        });
    });
}
