//! Port of MyGO examples/timeline at 2b2ff53d (MIT).
use plico::{Easing, prelude::*};
use std::time::Duration;

#[component]
#[rustfmt::skip]
pub(crate) fn intro(cx: &mut UiContext, run: &mut u64, paused: &mut bool, reverse: &mut bool) {
    let seek = cx.state(|| None::<f32>);
    let ms = Duration::from_millis;
    let mut tl = cx.timeline(
        "intro",
        TimelineOptions {
            run: *run,
            paused: *paused,
            reverse: *reverse,
            progress: seek.get(),
            ..Default::default()
        },
    );
    let slide = tl.tween(Tween::new(-420., 0., ms(450)));
    let grow = tl.tween_at(Tween::new(0.9, 1., ms(450)), with_previous(Duration::ZERO));
    let fade = tl.tween_at(Tween::new(0., 1., ms(300)).easing(Easing::Linear), at_time(ms(150)));
    tl.label("rows");
    let rows: [f32; 3] = std::array::from_fn(|i| {
        tl.tween_at(Tween::new(0., 1., ms(240)).easing(Easing::Linear), at_label("rows", ms(90 * i as u64)))
    });
    let bounce = tl.tween_at(Tween::new(10., 0., ms(360)).easing(Easing::Bounce(&Easing::EaseOut)), at_time(ms(450)));
    let (time, duration, progress) = (tl.time(), tl.duration(), tl.progress());
    column(cx).width_percent(100.).align(Align::Center).gap(18).clip(true) + |cx| {
        column(cx).width_percent(100.).max_width(300.).padding(22).gap(10).radius(16.).background(Color::Surface)
            .translate(slide, bounce).scale(grow, grow) + |cx|
        {
            text(cx, "A timeline").font_size(20).weight(700).opacity(fade).translate(0., (1. - fade) * 12.);
            for (name, amount) in ["Plan", "Build", "Ship"].into_iter().zip(rows) {
                row(cx).key(name).gap(8).opacity(amount).translate(0., (1. - amount) * 14.) + |cx| {
                    text(cx, name).color(Color::Muted);
                };
            }
        };
        row(cx).gap(8).wrap(true) + |cx| {
            if button(cx).text("Restart").primary().clicked() {
                *run = run.wrapping_add(1);
                cx.request_rebuild();
            }
            if button(cx).text("Pause").disabled(*paused).clicked() {
                *paused = true;
                cx.request_rebuild();
            }
            if button(cx).text("Play").disabled(!*paused).clicked() {
                *paused = false;
                cx.request_rebuild();
            }
            if button(cx).text("Reverse").clicked() {
                *reverse = !*reverse;
                cx.request_rebuild();
            }
        };
        row(cx).width_percent(100.).max_width(400.).gap(10).align(Align::Center) + |cx| {
            let mut value = f64::from(progress);
            let scrubber = slider(cx, "Playback position", &mut value, 0. ..=1.).width(1.).grow(1.).response();
            let next = (scrubber.pressed() || scrubber.changed()).then_some(value as f32);
            if seek.get() != next {
                seek.set(next);
                cx.request_rebuild();
            }
            text!(cx, "{} / {} ms", time.as_millis(), duration.as_millis()).font_size(12).width(96.)
                .color(Color::Muted);
        };
    };
}
