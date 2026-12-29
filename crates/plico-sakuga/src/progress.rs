//! Storm progress and completion artwork adapted from Sakuga VFX (MIT).

use plico::drawing::{Drawing, Point};
use plico_tree::prelude::*;

use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{burst, line, polygon, puff, shards},
};

const FINISH_SECONDS: f64 = 1.05;

/// Progress in the range 0–1. Only a transition to 1 plays completion artwork.
#[rustfmt::skip]
pub fn storm_progress<'a>(label: &'a str, fraction: f64) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        let value = if fraction.is_finite() { fraction.clamp(0., 1.) } else { 0. };
        let now = ui.now();
        ui.local_value(
            (value, now, None::<Duration>),
            |(last, at, completed), ui| {
                let calm = ui.reduced_motion();
                let elapsed = now.saturating_sub(*at).as_secs_f64();
                let speed = if elapsed > 0. { ((value - *last) / elapsed).clamp(0., 3.) } else { 0. };
                if value != *last {
                    *completed = (value == 1. && !calm).then_some(now);
                    *last = value;
                    *at = now;
                }
                if calm {
                    *completed = None;
                }
                let finished = completed.map(|at| now.saturating_sub(at).as_secs_f64()).filter(|&age| age < FINISH_SECONDS);
                ui.request_animation_frame_if(finished.is_some());
                crate::artwork(ui, [22., 107., 220., 18.], |ui| {
                    if !calm {
                        canvas((value, speed, finished), paint_storm).absolute(0., 0.).size(264., 218.).show(ui);
                        #[cfg(feature = "lettering")]
                        if let Some(age) = finished {
                            component_view(|ui: &mut Ui<'_>| {
                                lettering(ui, &super::effects::DON, Point::new(128., 55.), 145., age, FINISH_SECONDS)
                            }).show(ui);
                        } else if (0.28..0.95).contains(&value) {
                            component_view(|ui: &mut Ui<'_>| {
                                lettering(ui, &super::effects::GOGO, Point::new(115., 44.), 122., (value - 0.28) * 1.4,
                                    0.94)
                            }).show(ui);
                        }
                    }
                    column().absolute(22., 107.).width(220.).radius(7.).background(PAPER).border(2.6, INK).child(
                        progress_bar(label, value as f32).colors(if value == 1. { PINK } else { LAVENDER }, PAPER),
                    ).show(ui);
                });
            },
        );
    })
}

#[cfg(feature = "lettering")]
#[rustfmt::skip]
fn lettering(
    ui: &mut Ui<'_>,
    asset: &plico::ImageAsset,
    center: Point,
    size: f32,
    age: f64,
    life: f64,
) {
    let t = age / life;
    let settle = 0.55
        + 0.45 * super::effects::ease_out(age * 9.)
        + 0.16 * (-age * 6.).exp() * (age * 28.).sin();
    let width = size * settle as f32;
    let height = width * 0.58;
    image(asset).absolute(center.x as f32 - width / 2., center.y as f32 - height / 2.).size(width, height)
        .opacity((1. - ((t - 0.7) / 0.3).clamp(0., 1.).powi(2)) as f32).show(ui);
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
