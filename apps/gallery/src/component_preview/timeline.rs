//! Scrub, pause and reverse the card, title and staggered rows on one playhead.
//! @family Motion

use std::time::Duration;

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || (0_u64, false, false, None::<f32>),
        |(run, paused, reverse, seek), ui| {
            let ms = Duration::from_millis;
            column().width_full().max_width(520.).padding(24.).background(Color::Panel).show(ui, |ui| {
                ui.timeline(
                    TimelineOptions {
                        run: *run,
                        paused: *paused,
                        reverse: *reverse,
                        progress: *seek,
                        ..Default::default()
                    },
                    |ui, tl| {
                        let slide = tl.tween(Tween::new(-420., 0., ms(450)));
                        let grow = tl.tween_at(Tween::new(0.9, 1., ms(450)), with_previous(Duration::ZERO));
                        let fade = tl.tween_at(Tween::new(0., 1., ms(300)).easing(Easing::Linear),
                            at_time(ms(150)));
                        tl.label("rows");
                        let rows: [f32; 3] = std::array::from_fn(|i| {
                            tl.tween_at(Tween::new(0., 1., ms(240)).easing(Easing::Linear),
                                at_label("rows", ms(90 * i as u64)))
                        });
                        let bounce = tl.tween_at(
                            Tween::new(10., 0., ms(360)).easing(Easing::Bounce(&Easing::EaseOut)),
                            at_time(ms(450)));
                        let (time, duration, progress) =
                            (tl.time(), tl.duration(), tl.progress());
                        column().width_full().align(Align::Center).gap(18.).clip(true).show(ui, |ui| {
                            column().width_full().max_width(300.).padding(22.).gap(10.).radius(16.)
                                .background(Color::Surface).translate(slide, bounce).scale(grow).show(ui, |ui| {
                                row().opacity(fade).translate(0., (1. - fade) * 12.).show(ui, |ui| {
                                    text("A timeline").font_size(20.).weight(700).show(ui);
                                });
                                for (name, amount) in
                                    ["Plan", "Build", "Ship"].into_iter().zip(rows)
                                {
                                    row().key(name).gap(8.).opacity(amount)
                                        .translate(0., (1. - amount) * 14.).show(ui, |ui| {
                                        text(name).color(Color::Muted).show(ui);
                                    });
                                }
                            });
                            row().gap(8.).wrap(true).show(ui, |ui| {
                                if button("Restart").primary().show(ui).clicked() {
                                    *run = run.wrapping_add(1);
                                    ui.request_rebuild();
                                }
                                if button("Pause").disabled(*paused).show(ui).clicked() {
                                    *paused = true;
                                    ui.request_rebuild();
                                }
                                if button("Play").disabled(!*paused).show(ui).clicked() {
                                    *paused = false;
                                    ui.request_rebuild();
                                }
                                if button("Reverse").show(ui).clicked() {
                                    *reverse = !*reverse;
                                    ui.request_rebuild();
                                }
                            });
                            row().width_full().max_width(400.).gap(10.).align(Align::Center).show(ui, |ui| {
                                let mut value = f64::from(progress);
                                let scrubber =
                                    slider("Playback position", &mut value, 0. ..=1.).width(1.).grow(1.)
                                        .show(ui);
                                let next = (scrubber.pressed() || scrubber.changed())
                                    .then_some(value as f32);
                                if *seek != next {
                                    *seek = next;
                                    ui.request_rebuild();
                                }
                                fmt!(
                                    "{} / {} ms",
                                    time.as_millis(),
                                    duration.as_millis()
                                ).font_size(12.).color(Color::Muted).show(ui);
                            });
                        });
                    },
                );
            });
        },
    );
}
