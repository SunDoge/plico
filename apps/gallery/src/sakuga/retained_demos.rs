//! Retained-tree Sakuga VFX control demos.

use std::time::Duration;

use plico::drawing::{BezPath, Drawing, Point, Rect, Shape};
use plico_tree::prelude::*;

use super::{INK, LAVENDER, PAPER, PINK, VIOLET};

const WIDTH: f32 = 264.;
const HEIGHT: f32 = 218.;

fn stage(ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>)) {
    column()
        .width(WIDTH)
        .height(HEIGHT)
        .position(Position::Relative)
        .background(PAPER)
        .radius(14.)
        .align(Align::Center)
        .justify(Justify::Center)
        .gap(12.)
        .show(ui, body);
}

fn paint_burst(
    burst: &(Option<Duration>, Color),
    frame: CanvasFrame,
    drawing: &mut Drawing,
) -> bool {
    let Some(start) = burst.0 else {
        return false;
    };
    if frame.reduce_motion {
        return false;
    }
    let elapsed = frame.now.saturating_sub(start).as_secs_f64();
    let duration = 0.32;
    if elapsed >= duration {
        return false;
    }
    let t = elapsed / duration;
    let cx = f64::from(frame.size.width) * 0.5;
    let cy = f64::from(frame.size.height) * 0.5;
    for i in 0..8 {
        let angle = std::f64::consts::TAU * f64::from(i) / 8.;
        let r0 = 24. + t * 38.;
        let r1 = r0 + 18. * (1. - t);
        let p0 = Point::new(cx + angle.cos() * r0, cy + angle.sin() * r0);
        let p1 = Point::new(cx + angle.cos() * r1, cy + angle.sin() * r1);
        let mut path = BezPath::new();
        path.move_to(p0);
        path.line_to(p1);
        drawing.stroke(path, burst.1, 3. * (1. - t));
    }
    true
}

pub(crate) fn impact_demo(ui: &mut Ui<'_>) {
    ui.local(
        || None::<Duration>,
        |burst, ui| {
            stage(ui, |ui| {
                canvas((*burst, PINK), paint_burst)
                    .size(WIDTH, HEIGHT)
                    .absolute(0., 0.)
                    .show(ui);
                if button("Confirm").primary().show(ui).clicked() {
                    *burst = Some(ui.now());
                    ui.request_rebuild();
                }
            });
        },
    );
}

pub(crate) fn checkbox_demo(ui: &mut Ui<'_>) {
    ui.local(
        || (false, None::<Duration>),
        |(checked, burst), ui| {
            stage(ui, |ui| {
                canvas((*burst, VIOLET), paint_burst)
                    .size(WIDTH, HEIGHT)
                    .absolute(0., 0.)
                    .show(ui);
                if checkbox("Remember me", &mut *checked).show(ui).changed() {
                    *burst = Some(ui.now());
                    ui.request_rebuild();
                }
            });
        },
    );
}

pub(crate) fn progress_demo(ui: &mut Ui<'_>) {
    ui.local(
        || (false, None::<Duration>, 0.0f64),
        |(playing, start, progress), ui| {
            if *playing {
                let t0 = *start.get_or_insert(ui.now());
                let elapsed = ui.now().saturating_sub(t0).as_secs_f64();
                let next = (elapsed / 2.6).clamp(0., 1.);
                *progress = next;
                if next < 1. {
                    ui.request_animation_frame();
                } else {
                    *playing = false;
                }
            }
            stage(ui, |ui| {
                let mut val = *progress;
                if slider("Upload completion", &mut val, 0.0..=1.0)
                    .step(0.01)
                    .width(200.)
                    .show(ui)
                    .changed()
                {
                    *progress = val;
                    *playing = false;
                    *start = None;
                }
                row().gap(8.).align(Align::Center).show(ui, |ui| {
                    if button(if *playing { "Pause" } else { "Play" })
                        .primary()
                        .show(ui)
                        .clicked()
                    {
                        if *playing {
                            *playing = false;
                        } else {
                            if *progress >= 1. {
                                *progress = 0.;
                            }
                            *playing = true;
                            *start = Some(
                                ui.now()
                                    .saturating_sub(Duration::from_secs_f64(*progress * 2.6)),
                            );
                        }
                        ui.request_rebuild();
                    }
                    if *progress >= 1. {
                        text("Complete ✓").weight(600).color(INK).show(ui);
                    }
                });
            });
        },
    );
}

pub(crate) fn radio_demo(ui: &mut Ui<'_>) {
    ui.local(
        || (0usize, None::<Duration>),
        |(selected, burst), ui| {
            stage(ui, |ui| {
                canvas((*burst, LAVENDER), paint_burst)
                    .size(WIDTH, HEIGHT)
                    .absolute(0., 0.)
                    .show(ui);
                if radio_group(selected, &["Small", "Medium", "Large"]).show(ui) {
                    *burst = Some(ui.now());
                    ui.request_rebuild();
                }
            });
        },
    );
}

pub(crate) fn rating_demo(ui: &mut Ui<'_>) {
    ui.local(
        || (0usize, None::<Duration>),
        |(score, burst), ui| {
            stage(ui, |ui| {
                canvas((*burst, PINK), paint_burst)
                    .size(WIDTH, HEIGHT)
                    .absolute(0., 0.)
                    .show(ui);
                if rating(ui, "Rating", score, 5) {
                    *burst = Some(ui.now());
                    ui.request_rebuild();
                }
            });
        },
    );
}

pub(crate) fn slider_demo(ui: &mut Ui<'_>) {
    ui.local(
        || 30.0f64,
        |value, ui| {
            stage(ui, |ui| {
                canvas(*value, |&v, frame, drawing| {
                    let frac = (v / 100.).clamp(0., 1.);
                    let r = Rect::new(
                        24.,
                        36.,
                        24. + (f64::from(frame.size.width) - 48.) * frac,
                        44.,
                    );
                    drawing.fill(r.to_path(0.1), LAVENDER);
                    false
                })
                .size(WIDTH, 56.)
                .absolute(0., 0.)
                .show(ui);
                slider("Volume", value, 0.0..=100.0)
                    .step(1.)
                    .width(200.)
                    .show(ui);
            });
        },
    );
}

pub(crate) fn switch_demo(ui: &mut Ui<'_>) {
    ui.local(
        || (false, None::<Duration>),
        |(checked, burst), ui| {
            stage(ui, |ui| {
                canvas((*burst, VIOLET), paint_burst)
                    .size(WIDTH, HEIGHT)
                    .absolute(0., 0.)
                    .show(ui);
                if switch("Notifications", &mut *checked).show(ui).changed() {
                    *burst = Some(ui.now());
                    ui.request_rebuild();
                }
            });
        },
    );
}

pub(crate) fn input_demo(ui: &mut Ui<'_>) {
    ui.local(
        || (String::new(), None::<Duration>),
        |(value, burst), ui| {
            stage(ui, |ui| {
                canvas((*burst, LAVENDER), paint_burst)
                    .size(WIDTH, HEIGHT)
                    .absolute(0., 0.)
                    .show(ui);
                if text_input("Message", value).width(200.).show(ui).changed() {
                    *burst = Some(ui.now());
                    ui.request_rebuild();
                }
            });
        },
    );
}

pub(crate) fn toast_demo(ui: &mut Ui<'_>) {
    ui.local(ToastHost::default, |toasts, ui| {
        stage(ui, |ui| {
            if button("Notify").primary().show(ui).clicked() {
                toasts.add(Toast::message("Streak saved!"));
                ui.request_rebuild();
            }
        });
        toast_viewport(ui, toasts);
    });
}

pub(crate) fn tooltip_demo(ui: &mut Ui<'_>) {
    stage(ui, |ui| {
        button("Help").tooltip_immediate("Helpful hint!").show(ui);
    });
}
