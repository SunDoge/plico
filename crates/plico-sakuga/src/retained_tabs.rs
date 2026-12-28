//! Sakuga VFX tabs, shared by retained desktop, WASM, and test previews.

use std::f64::consts::FRAC_PI_2;

use plico::drawing::{Drawing, Point, Rect, RoundedRect};
use plico_tree::prelude::*;

use super::{
    INK, LAVENDER, PAPER, VIOLET,
    effects::{line, puff, ticks},
};

const HEIGHT: f32 = 218.;

#[derive(Clone, Copy, PartialEq)]
struct Streak {
    selected: usize,
    count: usize,
    slide: Animated,
    launch: Option<(Duration, f64)>,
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

/// A controlled tab strip with 74 px per item. External changes retarget the spring.
#[rustfmt::skip]
pub fn streak_tabs<'a>(
    label: &'a str,
    labels: &'a [&'a str],
    selected: &'a mut usize,
) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        if labels.is_empty() {
            return false;
        }
        let mut changed = false;
        let index = (*selected).min(labels.len() - 1);
        let width = 74. * labels.len() as f32;
        ui.local(
            || Streak {
                selected: index,
                count: labels.len(),
                slide: Animated::new(index as f64),
                launch: None,
            },
            |streak, ui| {
                let reduced = ui.reduced_motion();
                streak.slide.set_reduced(reduced);
                streak.count = labels.len();
                if reduced {
                    streak.launch = None;
                }
                crate::artwork(ui, [20., 95., width, 48.], |ui| {
                    let mut active = index;
                    canvas(*streak, paint_track).size(width + 42., HEIGHT).absolute(0., 0.).show(ui);
                    changed = tabs(&mut active, labels).aria_label(label).show_custom(
                        ui,
                        row().absolute(20., 95.),
                        |item, _| {
                            item.width(74.).height(46.).focus_ring_color(VIOLET).radius(11.)
                        },
                        |ui, label, _| {
                            text(label).font_size(12.).weight(760).color(INK).semantic_hidden().show(ui);
                        },
                    );
                    if changed {
                        *selected = active;
                    }
                    if active != streak.selected {
                        let now = ui.now();
                        let previous = streak.selected;
                        streak.selected = active;
                        let options = SpringOptions::physical(320., 23.);
                        streak.slide.retarget_spring(now, active as f64, options.physics());
                        streak.launch =
                            (!reduced).then(|| (now, (active as f64 - previous as f64).signum()));
                        ui.request_rebuild();
                    }
                    canvas(*streak, paint_streak).size(width + 42., HEIGHT).absolute(0., 0.).show(ui);
                });
            },
        );
        changed
    })
}

fn paint_track(streak: &Streak, frame: CanvasFrame, drawing: &mut Drawing) -> bool {
    panel(
        drawing,
        Rect::new(20., 101., 22. + 74. * streak.count as f64, 143.),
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
