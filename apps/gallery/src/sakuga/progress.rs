//! Storm progress and completion artwork adapted from Sakuga VFX (MIT).
use std::time::Duration;

use plico::{
    ImageAsset, NumericRange,
    drawing::{Drawing, Point},
};
use plico_tree::prelude::*;

use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{DON, GOGO, burst, ease_out, line, polygon, puff, shards},
};

const PLAY_SECONDS: f64 = 3.5;
const FINISH_SECONDS: f64 = 1.05;

#[derive(Default)]
struct State {
    playing_since: Option<(Duration, f64)>,
    value: f64,
    target: f64,
    manual: Option<(Duration, f64)>,
    completed: Option<Duration>,
}

impl State {
    fn sample(&mut self, now: Duration, calm: bool) -> f64 {
        if let Some((start, base)) = self.playing_since {
            let elapsed = (base + now.saturating_sub(start).as_secs_f64()).min(PLAY_SECONDS);
            self.value = ease_out(elapsed / PLAY_SECONDS);
            self.target = self.value;
            if elapsed >= PLAY_SECONDS {
                self.playing_since = None;
            }
            3. * (1. - elapsed / PLAY_SECONDS).powi(2) / PLAY_SECONDS
        } else if let Some((at, from)) = self.manual {
            let t = if calm {
                1.
            } else {
                (now.saturating_sub(at).as_secs_f64() / 0.13).min(1.)
            };
            self.value = from + (self.target - from) * ease_out(t);
            if t >= 1. {
                self.value = self.target;
                self.manual = None;
            }
            (3. * (self.target - from) * (1. - t).powi(2) / 0.13).max(0.)
        } else {
            0.
        }
    }

    fn toggle_play(&mut self, now: Duration) {
        if self.playing_since.take().is_some() {
            return;
        }
        if self.target >= 1. {
            self.value = 0.;
            self.target = 0.;
        }
        let elapsed = PLAY_SECONDS * (1. - (1. - self.value).cbrt());
        self.playing_since = Some((now, elapsed));
        self.manual = None;
        self.completed = None;
    }
}

#[component]
#[rustfmt::skip]
pub(crate) fn storm_progress(ui: &mut Ui<'_>) {
    ui.local(State::default, |state, ui| {
        let now = ui.now();
        let calm = ui.display_preferences().reduce_motion;
        let previous = state.value;
        let speed = state.sample(now, calm);
        if state.value == 1. && previous < 1. {
            state.completed = Some(now);
            ui.announce("Upload complete");
        }
        let finished = state.completed.map(|at| now.saturating_sub(at).as_secs_f64())
            .filter(|&age| !calm && age < FINISH_SECONDS && state.value == 1.);
        if state.playing_since.is_some() && calm {
            ui.request_rebuild_at(now + Duration::from_millis(150));
        } else if state.playing_since.is_some() || state.manual.is_some() || finished.is_some() {
            ui.request_animation_frame();
        }

        column().size(264., 218.).position(Position::Relative).background(PAPER).radius(14.).show(ui, |ui| {
            if !calm {
                canvas((state.value, speed, finished), paint_storm).absolute(0., 0.).size(264., 218.).show(ui);
                if let Some(age) = finished {
                    component_view(|ui: &mut Ui<'_>| {
                        lettering(ui, &DON, Point::new(128., 55.), 145., age, FINISH_SECONDS)
                    }).show(ui);
                } else if (0.28..0.95).contains(&state.value) {
                    component_view(|ui: &mut Ui<'_>| {
                        lettering(ui, &GOGO, Point::new(115., 44.), 122., (state.value - 0.28) * 1.4, 0.94)
                    }).show(ui);
                }
            }
            column().absolute(22., 107.).width(220.).radius(7.).background(PAPER).border(2.6, INK).show(ui, |ui| {
                progress_bar(
                    ui,
                    "Upload",
                    state.value as f32,
                    ProgressOptions {
                        fill: if state.value == 1. { PINK } else { LAVENDER },
                        track: PAPER,
                        ..Default::default()
                    },
                );
            });
            column().absolute(22., 133.).show(ui, |ui| {
                if state.value == 1. {
                    text("Complete ✓").font_size(14.).weight(760).color(INK).show(ui);
                } else {
                    text_fmt(format_args!("{:.0}%", state.value * 100.)).font_size(14.).weight(760).color(INK)
                        .show(ui);
                }
            });
            let range = NumericRange {
                min: 0.,
                max: 1.,
                step: 0.01,
                value: state.target,
                high: None,
                vertical: false,
                reversed: false,
            };
            let mut desired = range.snap_to_grid(state.target);
            if slider("Upload completion", &mut desired, range.min..=range.max).step(range.step).absolute(91., 163.)
                .size(149., 43.).show(ui).changed()
            {
                state.playing_since = None;
                state.target = desired;
                state.manual = Some((now, state.value));
                state.completed = None;
                ui.request_rebuild();
            }
            if button(if state.playing_since.is_some() { "Pause" } else { "Play" }).absolute(23., 165.)
                .size(60., 40.).show(ui).clicked()
            {
                state.toggle_play(now);
                ui.request_rebuild();
            }
        });
    });
}

fn lettering(ui: &mut Ui<'_>, asset: &ImageAsset, center: Point, size: f32, age: f64, life: f64) {
    let t = age / life;
    let settle = 0.55 + 0.45 * ease_out(age * 9.) + 0.16 * (-age * 6.).exp() * (age * 28.).sin();
    let width = size * settle as f32;
    let height = width * 0.58;
    image(asset)
        .absolute(center.x as f32 - width / 2., center.y as f32 - height / 2.)
        .size(width, height)
        .opacity((1. - ((t - 0.7) / 0.3).clamp(0., 1.).powi(2)) as f32)
        .show(ui);
}

fn paint_storm(
    &(progress, speed, finished): &(f64, f64, Option<f64>),
    _: CanvasFrame,
    art: &mut Drawing,
) -> bool {
    if let Some(age) = finished {
        let center = Point::new(155., 111.);
        burst(art, center, 100., age);
        shards(art, center, age);
        if age < 0.72 {
            puff(art, Point::new(82., 124.), 13., age / 0.72, 1);
            puff(art, Point::new(214., 117.), 11., age / 0.72, 2);
        }
    } else if progress > 0. && progress < 1. {
        let tip = 23. + 218. * progress;
        let stem = 9. + 13. * progress;
        puff(art, Point::new(tip - 7. - speed * 13., 99.), stem, 0.03, 0);
        puff(
            art,
            Point::new(tip - 17. - speed * 17., 84.),
            stem * 0.78,
            0.1,
            2,
        );
        if speed > 0.05 {
            for i in 0..3 {
                let y = 88. + f64::from(i) * 8.;
                line(
                    art,
                    Point::new(tip - 29., y),
                    Point::new(tip - 44. - speed * 30., y),
                    VIOLET,
                    1.25,
                );
            }
        }
        line(
            art,
            Point::new(23., 125.),
            Point::new(tip, 125.),
            VIOLET,
            1.1,
        );
        for (i, u) in [0.14, 0.31, 0.5, 0.69, 0.87].into_iter().enumerate() {
            let offset = ((progress - u) * 8.).clamp(0., 1.);
            let x = 23. + u * 218.;
            let y = 125. - (offset * std::f64::consts::PI).sin() * (7. + 3. * i as f64);
            let rock = polygon([
                Point::new(x - 3., y + 2.),
                Point::new(x - 1., y - 3.),
                Point::new(x + 4., y - 2.),
                Point::new(x + 5., y + 2.),
            ]);
            art.fill(rock.clone(), LAVENDER);
            art.stroke(rock, VIOLET, 1.15);
        }
    }
    false
}
