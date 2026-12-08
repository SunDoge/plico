use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{PON, age, burst, ease_out, glint, puff, star, ticks},
};
use plico::drawing::{Drawing, Point};
use plico_tree::{prelude::*, widgets::rating_base};
use std::{f64::consts::FRAC_PI_2, time::Duration};

#[rustfmt::skip]
pub(crate) fn radio(ui: &mut Ui<'_>) {
    ui.local(
        || (0usize, None::<Duration>),
        |(selected, hit), ui| {
            column().size(264., 218.).background(PAPER).radius(14.).show(ui, |ui| {
                if radio_group(selected, &["Small", "Medium", "Large"]).show_custom(
                    ui,
                    column().absolute(52., 53.),
                    |item, _| {
                        item.size(154., 44.).gap(12.).justify(Justify::Start).focus_ring_color(VIOLET)
                    },
                    |ui, label, active| {
                        let animation = Animation {
                            spring: SpringOptions {
                                stiffness: 520.,
                                damping: 14.,
                                ..Default::default()
                            },
                            ..Animation::SMOOTH
                        };
                        let scale = ui.animate_to(f32::from(active), animation).max(0.);
                        row().size(25., 25.).radius(12.5).corner_smoothing(0.).background(PAPER).border(2.6, INK)
                            .align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                                if scale > 0.001 {
                                    row().size(13., 13.).radius(6.5)
                                        .background(if active { PINK } else { LAVENDER }).scale(scale)
                                        .show(ui, |_| {});
                                }
                            });
                        text(label).font_size(15.).weight(700).color(INK).semantic_hidden().show(ui);
                    },
                ) {
                    *hit = Some(ui.now());
                    ui.request_rebuild();
                }
                if let Some(age) = age(ui, *hit, 0.82) {
                    let y = 75. + 44. * *selected as f64;
                    canvas((age, y), |&(age, y), _, art| {
                        ticks(art, Point::new(65., y), age, -2.3);
                        for (i, [x, dy, delay]) in
                            [[92., -17., 0.], [141., 8., 0.12]].into_iter().enumerate()
                        {
                            let life = (age - delay) / 0.65;
                            if (0. ..1.).contains(&life) {
                                puff(art, Point::new(x + age * 14., y + dy), 9., life, i);
                            }
                        }
                        false
                    }).absolute(0., 0.).size(264., 218.).show(ui);
                    word(ui, Point::new(145., (y - 47.).max(26.)), 86., age, 0.82);
                }
            });
        },
    );
}

#[rustfmt::skip]
pub(crate) fn rating(ui: &mut Ui<'_>) {
    ui.local(
        || (0usize, None::<(Duration, usize)>),
        |(score, hit), ui| {
            column().size(264., 218.).background(PAPER).radius(14.).show(ui, |ui| {
                let before = *score;
                column().absolute(22., 99.).show(ui, |ui| {
                    if rating_base(ui, "Rating", score, 5, 44.) {
                        *hit = Some((ui.now(), before));
                        ui.request_rebuild();
                    }
                });
                let motion = hit.and_then(|(start, before)| {
                    age(ui, Some(start), 1.16).map(|age| (age, before))
                });
                canvas((*score, motion), paint_stars).absolute(0., 0.).size(264., 218.).show(ui);
                if let Some((age, before)) = motion.filter(|_| *score > 0) {
                    let p = Point::new(44. + 44. * (*score - 1) as f64, 121.);
                    let t = age - 0.06 * score.saturating_sub(before + 1) as f64;
                    word(ui, Point::new(p.x.clamp(52., 210.), 61.), 94., t, 0.85);
                }
            });
        },
    );
}

#[rustfmt::skip]
fn paint_stars(&(score, motion): &(usize, Option<(f64, usize)>), _: CanvasFrame, art: &mut Drawing) -> bool {
    if let Some((age, before)) = motion.filter(|_| score > 0) {
        let p = Point::new(44. + 44. * (score - 1) as f64, 121.);
        let t = age - 0.06 * score.saturating_sub(before + 1) as f64;
        if score == 5 {
            burst(art, p, 41., t);
        }
        ticks(art, p, t, -FRAC_PI_2);
        glint(art, Point::new(p.x - 13., p.y - 26.), t - 0.27);
    }
    for i in 1..=5 {
        let center = Point::new(44. + 44. * (i - 1) as f64, 121.);
        let pop = motion.and_then(|(time, before)| {
            (i > before && i <= score).then(|| time - 0.06 * (i - before - 1) as f64)
        });
        let r = pop.map_or(16., |p| {
            if p < 0. { 16. } else { 16. * (1. - 0.65 * (p * 29.).cos() * (-p * 9.).exp()) }
        });
        let filled = i <= score && pop.is_none_or(|p| p >= 0.);
        let path = star(center, r);
        art.fill(path.clone(), if filled { LAVENDER } else { PAPER });
        art.stroke(path, INK, 2.45);
        if let Some(p) = pop.filter(|p| (0. ..0.4).contains(p)) {
            puff(art, Point::new(center.x, center.y + 18.), 6., p / 0.4, i);
        }
    }
    false
}

#[rustfmt::skip]
fn word(ui: &mut Ui<'_>, center: Point, size: f32, age: f64, life: f64) {
    let t = age / life;
    if !(0. ..1.).contains(&t) {
        return;
    }
    let settle = 0.55 + 0.45 * ease_out(age * 9.) + 0.16 * (-age * 6.).exp() * (age * 28.).sin();
    let width = size * settle as f32;
    let height = width * 0.58;
    column().absolute(center.x as f32 - width / 2., center.y as f32 - height / 2.).size(width, height)
        .opacity((1. - ((t - 0.7) / 0.3).clamp(0., 1.).powi(2)) as f32).show(ui, |ui| {
            image(&PON).size(width, height).show(ui);
        });
}
