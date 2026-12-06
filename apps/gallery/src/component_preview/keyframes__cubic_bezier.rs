//! Compare constant speed with the fade timing curve from MyGO's Wind example.
//! @name Cubic Bézier

use plico::{Easing, Keyframe, KeyframeOptions, prelude::*};
use std::time::Duration;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let run = cx.state(|| 0_u64);
    if button(cx).text("Reverse direction").clicked() {
        run.set(run.get().wrapping_add(1));
    }
    for (label, ease) in [
        ("Linear", Easing::Linear),
        ("Wind fade", Easing::cubic_bezier(0., 0., 0.58, 1.)),
    ] {
        column(cx).key(label).gap(4) + |cx| {
            text(cx, label);
            let frames = [
                Keyframe::new(Duration::ZERO, 0.),
                Keyframe::new(
                    Duration::from_secs(1),
                    if run.get().is_multiple_of(2) { 1. } else { 0. },
                ).easing(ease),
            ];
            let amount = cx.keyframes(
                "progress",
                &frames,
                KeyframeOptions {
                    run: run.get(),
                    ..Default::default()
                },
            );
            row(cx).width(160.).height(12.).radius(6.).border(1., Color::Border) + |cx| {
                row(cx).aria_label(label).width(12.).height(12.).radius(6.).background(Color::Accent)
                    .translate(amount * 148., 0.) + |_cx|
                {};
            };
        };
    }
}
