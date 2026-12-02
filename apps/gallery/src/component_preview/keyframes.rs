//! Replay a moving card without a discontinuity when the run is interrupted.
//! @family Motion
//! MyGO examples/gallery/main.go, “Keyframe sequences”, at 2b2ff53d (MIT).
use plico::{Easing, Keyframe, KeyframeOptions, prelude::*};
use std::time::Duration;

const FRAMES: [Keyframe; 4] = [
    Keyframe::new(Duration::ZERO, 0.),
    Keyframe::new(Duration::from_millis(250), 1.).easing(Easing::EaseOut),
    Keyframe::new(Duration::from_millis(650), 0.4).easing(Easing::EaseInOut),
    Keyframe::new(Duration::from_secs(1), 0.).easing(Easing::EaseInOut),
];

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let run = cx.state(|| 0_u64);
    if button(cx).text("Replay the sequence").clicked() {
        run.set(run.get().wrapping_add(1));
    }
    column(cx).width_percent(100.).max_width(360.).height(220.).radius(10.).border(1., Color::Border).clip(true)
    + |cx|
    {
        let value = cx.keyframes(
            "pose",
            &FRAMES,
            KeyframeOptions {
                run: run.get(),
                ..Default::default()
            },
        );
        let scale = 1. + 0.08 * value;
        row(cx).absolute(40., 80.).width(160.).height(55.).translate(80. * value, 0.).scale(scale, scale)
            .background(Color::Accent).radius(8.).align(Align::Center).justify(Justify::Center)
            .aria_label("Moving card") + |cx|
        {
            text(cx, "Four timed keyframes").font_size(12).weight(700).color(Color::OnAccent);
        };
    };
}
