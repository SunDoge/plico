use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{DON, GOGO, age, burst, ease_out, line, polygon, puff, shards, word},
    stage,
};
use plico::{
    NumericRange,
    drawing::{Drawing, Point},
    prelude::*,
    widgets::{ProgressOptions, progress_bar},
};
use std::time::Duration;

#[component]
#[rustfmt::skip]
pub(crate) fn storm_progress(cx: &mut UiContext) {
    const PLAY_SECONDS: f64 = 3.5;
    let load = cx.state(|| None::<Duration>);
    let requested = cx.state(|| 0.);
    let finished = cx.state(|| None::<Duration>);
    let before = cx.state(|| 0.);
    let now = cx.now();
    let calm = cx.display_preferences().reduce_motion;
    let elapsed = load.get().map(|start| (now - start).as_secs_f64());
    let target = elapsed.map_or(requested.get(), |t| ease_out(t / PLAY_SECONDS));
    let progress = if elapsed.is_some() {
        cx.jump("storm fraction", target as f32)
    } else {
        cx.animate("storm fraction", target as f32, Duration::from_millis(130))
    }.clamp(0., 1.);
    if let Some(t) = elapsed
        && t < PLAY_SECONDS
    {
        if calm {
            cx.request_rebuild_at(now + Duration::from_millis(150));
        } else {
            cx.request_animation_frame();
        }
    }
    if progress == 1. && before.get() < 1. {
        finished.set(Some(now));
        cx.announce("Upload complete");
    }
    before.set(progress);

    stage(cx) + |cx| {
        let done = age(cx, finished.get().filter(|_| progress == 1.), 1.05);
        let mut art = Drawing::default();
        let tip = 23. + 218. * f64::from(progress);
        if let Some(t) = done {
            let p = Point::new(155., 111.);
            burst(&mut art, p, 100., t);
            shards(&mut art, p, t);
            if t < 0.72 {
                puff(&mut art, Point::new(82., 124.), 13., t / 0.72, 1);
                puff(&mut art, Point::new(214., 117.), 11., t / 0.72, 2);
            }
            word(cx, &DON, Point::new(128., 55.), 145., t, 1.05);
        } else if !calm && progress > 0. && progress < 1. {
            let speed = elapsed.map_or_else(|| f64::from(cx.velocity("storm fraction")).max(0.),
                |t| 3. * (1. - t / PLAY_SECONDS).max(0.).powi(2) / PLAY_SECONDS);
            let p = f64::from(progress);
            let stem = 9. + 13. * p;
            puff(&mut art, Point::new(tip - 7. - speed * 13., 99.), stem, 0.03, 0);
            puff(&mut art, Point::new(tip - 17. - speed * 17., 84.), stem * 0.78, 0.1, 2);
            if speed > 0.05 {
                for i in 0..3 {
                    let y = 88. + f64::from(i) * 8.;
                    line(&mut art, Point::new(tip - 29., y), Point::new(tip - 44. - speed * 30., y), VIOLET, 1.25);
                }
            }
            line(&mut art, Point::new(23., 125.), Point::new(tip, 125.), VIOLET, 1.1);
            for (i, u) in [0.14, 0.31, 0.5, 0.69, 0.87].into_iter().enumerate() {
                let offset = ((p - u) * 8.).clamp(0., 1.);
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
            if p > 0.28 && p < 0.95 {
                word(cx, &GOGO, Point::new(115., 44.), 122., (p - 0.28) * 1.4, 0.94);
            }
        }
        cx.draw(art);

        column(cx).absolute(22., 107.).width(220.).radius(7.).background(PAPER).border(2.6, INK).children(|cx| {
            progress_bar(
                cx,
                "Upload",
                progress,
                ProgressOptions {
                    fill: if progress == 1. { PINK } else { LAVENDER },
                    track: PAPER,
                    ..Default::default()
                },
            )
        });
        text!(
            cx,
            "{}",
            if progress == 1. {
                "Complete ✓".into()
            } else {
                format!("{:.0}%", progress * 100.)
            }
        ).absolute(22., 133.).font_size(14).weight(760).color(INK);
        let range = NumericRange {
            min: 0.,
            max: 1.,
            step: 0.01,
            value: target,
            high: None,
            vertical: false,
            reversed: false,
        };
        let mut desired = range.snap_to_grid(target);
        if slider(cx, "Upload completion", &mut desired, range.min..=range.max).step(range.step).absolute(91., 163.)
            .width(149.).height(43.).changed()
        {
            load.set(None);
            requested.set(desired);
            finished.set(None);
        }
        if button(cx).text("Play").absolute(23., 165.).width(60.).height(40.).clicked() {
            load.set(Some(now));
            before.set(0.);
            finished.set(None);
        }
    };
}
