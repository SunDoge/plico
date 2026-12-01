use super::{
    INK, LAVENDER, PAPER, VIOLET,
    effects::{age, line, puff, ticks},
    stage,
};
use plico::{
    TextBuffer,
    drawing::{Drawing, Point},
    prelude::*,
};
use std::{f64::consts::FRAC_PI_2, time::Duration};

#[derive(Clone, Copy, PartialEq)]
struct Dust {
    start: Duration,
    x: f64,
}

#[component]
#[rustfmt::skip]
pub(crate) fn dust_input(cx: &mut UiContext, buffer: &TextBuffer) {
    let focus = cx.state(|| false);
    let focus_at = cx.state(|| None::<Duration>);
    let pending = cx.state(|| None::<Duration>);
    let edited_at = cx.state(|| None::<Duration>);
    let dust = cx.state(Vec::<Dust>::new);
    let now = cx.now();
    let calm = cx.display_preferences().reduce_motion;
    stage(cx) + |cx| {
        let before = focus.get();
        let response = column(cx).absolute(20., 91.).width(224.).height(50.) + |cx| {
            let t = age(cx, edited_at.get(), 0.24);
            let scale =
                t.map_or(1., |t| 1. - 0.018 * (t * 31.).sin() * (-t * 9.).exp()) as f32;
            column(cx).absolute(4., 5.).width(224.).height(50.).radius(14.).background(LAVENDER).end();
            text_input(cx, "Message", buffer).width(224.).height(50.).padding_x(15).radius(14.)
                .border(2.7, if before { VIOLET } else { INK }).background(PAPER).color(INK).font_size(16)
                .scale(scale, scale).placeholder("Type something…").response()
        };
        let mut particles = dust.get();
        if calm {
            particles.clear();
            pending.set(None);
        } else if let Some(start) = pending.get() {
            if let Some([x, _, _, _]) = buffer.caret_box() {
                particles.push(Dust {
                    start,
                    x: (35. + f64::from(x)).clamp(23., 241.),
                });
                pending.set(None);
            } else if now - start < Duration::from_millis(100) {
                cx.request_animation_frame();
            } else {
                pending.set(None);
            }
        }
        if response.inner.changed() && !calm {
            pending.set(Some(now));
            edited_at.set(Some(now));
            cx.request_animation_frame();
        }
        let focused = response.inner.focused();
        if focused != before {
            focus.set(focused);
            if focused && !calm {
                focus_at.set(Some(now));
            }
            cx.request_rebuild();
        }
        let mut art = Drawing::default();
        if let Some(t) = age(cx, focus_at.get(), 0.5) {
            ticks(&mut art, Point::new(236., 91.), t, -1.05);
        }
        particles.retain(|dust| now - dust.start < Duration::from_millis(420));
        for (i, particle) in particles.iter().enumerate() {
            if let Some(t) = age(cx, Some(particle.start), 0.42) {
                let p = Point::new(particle.x, 133.);
                puff(&mut art, p, 6., t / 0.42, i);
                if i % 3 == 0 {
                    line(&mut art, p, Point::new(p.x + t * 24., p.y - 8.), VIOLET, (0.42 - t) * 3.);
                }
            }
        }
        if !particles.is_empty() || focus_at.get().is_some() {
            column(cx).absolute(0., 0.).width(264.).height(218.).children(|cx| cx.draw(art));
        }
        dust.set(particles);
    };
}

#[component]
#[rustfmt::skip]
pub(crate) fn streak_tabs(cx: &mut UiContext, selected: &mut usize) {
    const LABELS: [&str; 3] = ["Overview", "Files", "Notes"];
    let launch = cx.state(|| None::<(Duration, f32)>);
    let now = cx.now();
    stage(cx) + |cx| {
        let target = (*selected).min(2) as f32;
        let position = cx.spring(
            "tab slide",
            target,
            SpringOptions {
                stiffness: 320.,
                damping: 23.,
                ..Default::default()
            },
        );
        let speed = cx.velocity("tab slide");
        let stretch = (speed.abs() * 2.8).min(18.);
        let x = 20. + position * 74.;
        column(cx).absolute(20., 101.).width(224.).height(42.).radius(12.).background(LAVENDER).border(2.5, INK)
            .end();
        column(cx).absolute(0., 95.).translate(x - stretch * 0.5, 0.).width(76. + stretch).height(47.).radius(11.)
            .background(PAPER).border(2.8, INK).end();
        let before = *selected;
        tabs_base(cx, selected, LABELS.len()).list(|layout| layout.absolute(20., 95.)).children(|cx, tabs| {
            for (i, label) in LABELS.into_iter().enumerate() {
                tabs.tab(cx, i, label).style(|tab| {
                    tab.width(74.).height(46.).align(Align::Center).justify(Justify::Center)
                }).children(|cx| {
                    let focused = cx.is_focused();
                    text(cx, label).font_size(12).weight(760).color(if focused { VIOLET } else { INK });
                });
            }
        });
        if *selected != before && !cx.display_preferences().reduce_motion {
            launch.set(Some((now, (*selected as f32 - before as f32).signum())));
        }
        if let Some((start, direction)) = launch.get()
            && let Some(t) = age(cx, Some(start), 0.88)
        {
            let mut art = Drawing::default();
            let center = Point::new(58. + 74. * *selected as f64, 94.);
            ticks(&mut art, center, t - 0.23, -FRAC_PI_2);
            let tail = f64::from(direction);
            let life = (t - 0.16) / 0.72;
            if (0. ..1.).contains(&life) {
                puff(&mut art, Point::new(center.x - 40. * tail, 116.), 10., life, 1);
            }
            for i in 0..3 {
                let y = 104. + f64::from(i) * 11.;
                let x = f64::from(x) + if tail > 0. { 0. } else { 76. };
                line(&mut art, Point::new(x, y), Point::new(x - 22. * tail, y), VIOLET, (0.34 - t).max(0.) * 4.);
            }
            column(cx).absolute(0., 0.).width(264.).height(218.).children(|cx| cx.draw(art));
        }
        text(
            cx,
            ["Project overview", "Project files", "Project notes"][(*selected).min(2)],
        ).absolute(20., 158.).font_size(13).color(INK);
    };
}
