use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{PON, age, burst, glint, puff, star, ticks, word},
    stage,
};
use plico::{
    drawing::{Drawing, Point},
    prelude::*,
};
use std::{f64::consts::FRAC_PI_2, time::Duration};

#[component]
#[rustfmt::skip]
pub(crate) fn pop_radio(cx: &mut UiContext, labels: &[&str], selected: &mut usize) {
    let hit = cx.state(|| None::<Duration>);
    let now = cx.now();
    stage(cx) + |cx| {
        plico::widgets::radio_group_layout(cx).absolute(52., 53.).gap(0).children(|cx| {
            for (i, label) in labels.iter().enumerate() {
                let on = *selected == i;
                if radio_base(cx, label, on).key(i).width(154.).height(44.).gap(12).align(Align::Center)
                    .children(|cx| {
                    let focused = cx.is_focused();
                    let scale = cx.spring(
                        "radio dot",
                        f32::from(on),
                        SpringOptions {
                            stiffness: 520.,
                            damping: 14.,
                            ..Default::default()
                        },
                    ).max(0.);
                    column(cx).width(25.).height(25.).radius(12.5).corner_smoothing(0.).background(PAPER)
                        .border(2.6, if focused { VIOLET } else { INK }).align(Align::Center)
                        .justify(Justify::Center) + |cx|
                    {
                        if scale > 0.001 {
                            column(cx).width(13.).height(13.).radius(6.5)
                                .background(if on { PINK } else { LAVENDER }).scale(scale, scale).end();
                        }
                    };
                    text(cx, *label).font_size(15).weight(700).color(INK);
                }).response.clicked()
                    && !on
                {
                    *selected = i;
                    hit.set(Some(now));
                    cx.request_rebuild();
                }
            }
        });
        if let Some(t) = age(cx, hit.get(), 0.82) {
            let y = 75. + 44. * *selected as f64;
            let p = Point::new(65., y);
            let mut art = Drawing::default();
            ticks(&mut art, p, t, -2.3);
            for (i, [x, dy, delay]) in
                [[92., -17., 0.], [141., 8., 0.12]].into_iter().enumerate()
            {
                let life = (t - delay) / 0.65;
                if (0. ..1.).contains(&life) {
                    puff(&mut art, Point::new(x + t * 14., y + dy), 9., life, i);
                }
            }
            cx.draw(art);
            word(cx, &PON, Point::new(145., (y - 47.).max(26.)), 86., t, 0.82);
        }
    };
}

#[component]
#[rustfmt::skip]
pub(crate) fn pop_rating(cx: &mut UiContext, score: &mut f64) {
    let hit = cx.state(|| None::<(Duration, u8)>);
    let now = cx.now();
    stage(cx) + |cx| {
        let previous = *score as u8;
        let mut focused = false;
        plico::widgets::radio_group_layout(cx).aria_label("Rating").absolute(22., 99.)
            .flex_direction(FlexDirection::Row).gap(0).children(|cx| {
            for n in 1_u8..=5 {
                let label = format!("{n} of 5 stars");
                let item = radio_base(cx, &label, *score == f64::from(n)).key(u64::from(n)).width(44.)
                    .height(44.).children(|cx| cx.is_focused());
                focused |= item.inner;
                if item.response.clicked() {
                    let picked = f64::from(n);
                    *score = if *score == picked { 0. } else { picked };
                    cx.request_rebuild();
                }
            }
        });
        let score = *score as u8;
        if score != previous {
            hit.set(Some((now, previous)));
        }
        let hit = hit.get();
        let t = age(cx, hit.map(|x| x.0), 1.16);
        let mut art = Drawing::default();
        if let Some((t, (_, before))) = t.zip(hit).filter(|_| score > 0) {
            let p = Point::new(44. + 44. * f64::from(score - 1), 121.);
            let t = t - 0.06 * f64::from(score.saturating_sub(before + 1));
            if score == 5 {
                burst(&mut art, p, 41., t);
            }
            ticks(&mut art, p, t, -FRAC_PI_2);
            glint(&mut art, Point::new(p.x - 13., p.y - 26.), t - 0.27);
            word(cx, &PON, Point::new(p.x.clamp(52., 210.), 61.), 94., t, 0.85);
        }
        for i in 1..=5 {
            let c = Point::new(44. + 44. * f64::from(i - 1), 121.);
            let pop = t.zip(hit).and_then(|(time, (_, before))| {
                (i > before && i <= score).then(|| time - 0.06 * f64::from(i - before - 1))
            });
            let r = pop.map_or(16., |p| {
                if p < 0. { 16. } else { 16. * (1. - 0.65 * (p * 29.).cos() * (-p * 9.).exp()) }
            });
            let filled = i <= score && pop.is_none_or(|p| p >= 0.);
            let path = star(c, r);
            art.fill(path.clone(), if filled { LAVENDER } else { PAPER });
            art.stroke(path, if focused { VIOLET } else { INK }, 2.45);
            if let Some(p) = pop.filter(|p| (0. ..0.4).contains(p)) {
                puff(&mut art, Point::new(c.x, c.y + 18.), 6., p / 0.4, usize::from(i));
            }
        }
        cx.draw(art);
    };
}
