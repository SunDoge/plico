//! Sakuga VFX tabs, shared by retained desktop, WASM, and test previews.

use std::{f64::consts::FRAC_PI_2, time::Duration};

use plico::{
    SpringOptions,
    drawing::{Drawing, Point, Rect, RoundedRect},
};
use plico_motion::Animated;
use plico_tree::prelude::*;

use super::{
    INK, LAVENDER, PAPER, VIOLET,
    effects::{line, puff, ticks},
};

const LABELS: [&str; 3] = ["Overview", "Files", "Notes"];
const PANELS: [&str; 3] = ["Project overview", "Project files", "Project notes"];
const WIDTH: f32 = 264.;
const HEIGHT: f32 = 218.;

#[derive(Clone, Copy, PartialEq)]
struct Streak {
    selected: usize,
    slide: Animated,
    launch: Option<(Duration, f64)>,
}

impl Default for Streak {
    fn default() -> Self {
        Self {
            selected: 0,
            slide: Animated::new(0.),
            launch: None,
        }
    }
}

impl Streak {
    fn x(self, frame: CanvasFrame) -> f64 {
        let tab = if frame.reduce_motion {
            self.slide.target()
        } else {
            self.slide.value(frame.now)
        };
        20. + tab * 74.
    }
}

pub(crate) fn preview(ui: &mut Ui<'_>) {
    ui.local(Streak::default, |streak, ui| {
        let reduced = ui.display_preferences().reduce_motion;
        streak.slide.set_reduced(reduced);
        if reduced {
            streak.launch = None;
        }

        column()
            .width(WIDTH)
            .height(HEIGHT)
            .radius(14.)
            .background(PAPER)
            .show(ui, |ui| {
                canvas(*streak, paint_track)
                    .size(WIDTH, HEIGHT)
                    .absolute(0., 0.)
                    .show(ui);
                let previous = streak.selected;
                if tabs(&mut streak.selected, &LABELS)
                    .aria_label("Project")
                    .show_custom(
                        ui,
                        row().absolute(20., 95.),
                        |item, _| {
                            item.width(74.)
                                .height(46.)
                                .focus_ring_color(VIOLET)
                                .radius(11.)
                        },
                        |ui, label, _| {
                            text(label)
                                .font_size(12.)
                                .weight(760)
                                .color(INK)
                                .semantic_hidden()
                                .show(ui);
                        },
                    )
                {
                    let now = ui.now();
                    let options = SpringOptions {
                        stiffness: 320.,
                        damping: 23.,
                        ..SpringOptions::default()
                    };
                    streak
                        .slide
                        .retarget_spring(now, streak.selected as f64, options.physics());
                    streak.launch = (!reduced)
                        .then(|| (now, (streak.selected as f64 - previous as f64).signum()));
                }
                canvas(*streak, paint_streak)
                    .size(WIDTH, HEIGHT)
                    .absolute(0., 0.)
                    .show(ui);
                column().absolute(20., 158.).show(ui, |ui| {
                    text(PANELS[streak.selected])
                        .font_size(13.)
                        .color(INK)
                        .show(ui);
                });
            });
    });
}

fn paint_track(streak: &Streak, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    panel(
        drawing,
        Rect::new(20., 101., 244., 143.),
        12.,
        2.5,
        LAVENDER,
    );
    let active = !frame.reduce_motion && streak.slide.active(frame.now);
    let stretch = if active {
        (streak.slide.velocity_at(frame.now).abs() * 2.8).min(18.)
    } else {
        0.
    };
    let x = streak.x(frame) - stretch * 0.5;
    panel(
        drawing,
        Rect::new(x, 95., x + 76. + stretch, 142.),
        11.,
        2.8,
        PAPER,
    );
    active
}

fn panel(drawing: &mut Drawing, rect: Rect, radius: f64, border: f64, background: Color) {
    drawing.fill_rounded_rect(RoundedRect::from_rect(rect, radius), background);
    drawing.stroke_rounded_rect_with_opacity(
        RoundedRect::from_rect(
            rect.inflate(-border * 0.5, -border * 0.5),
            radius - border * 0.5,
        ),
        INK,
        1.,
        border,
    );
}

fn paint_streak(streak: &Streak, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    let Some((start, tail)) = streak.launch.filter(|_| !frame.reduce_motion) else {
        return false;
    };
    let time = frame.now.saturating_sub(start).as_secs_f64();
    if time >= 0.88 {
        return false;
    }
    let center = Point::new(58. + 74. * streak.selected as f64, 94.);
    ticks(drawing, center, time - 0.23, -FRAC_PI_2);
    let life = (time - 0.16) / 0.72;
    if (0. ..1.).contains(&life) {
        puff(
            drawing,
            Point::new(center.x - 40. * tail, 116.),
            10.,
            life,
            1,
        );
    }
    let x = streak.x(frame) + if tail > 0. { 0. } else { 76. };
    for i in 0..3 {
        let y = 104. + f64::from(i) * 11.;
        line(
            drawing,
            Point::new(x, y),
            Point::new(x - 22. * tail, y),
            VIOLET,
            (0.34 - time).max(0.) * 4.,
        );
    }
    true
}
