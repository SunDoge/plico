use super::{
    INK, PAPER, PINK, VIOLET,
    effects::{ZUZA, age, ease_out, line, puff, shards, word},
    stage,
};
use plico::{
    drawing::{Drawing, Point},
    prelude::*,
};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
struct Toast {
    born: Duration,
    closing: Option<Duration>,
}

#[component]
#[rustfmt::skip]
pub(crate) fn streak_toast(cx: &mut UiContext) {
    let notification = cx.state(|| None::<Toast>);
    let now = cx.now();
    let calm = cx.display_preferences().reduce_motion;
    stage(cx).clip(true) + |cx| {
        if button(cx).text("Show toast").absolute(77., 168.).width(110.).height(44.).clicked() {
            notification.set(Some(Toast {
                born: now,
                closing: None,
            }));
            cx.announce("Saved successfully!");
        }
        let Some(mut toast) = notification.get() else {
            return;
        };
        let deadline = toast.born + Duration::from_millis(2600);
        if now >= deadline && toast.closing.is_none() {
            toast.closing = Some(now);
            notification.set(Some(toast));
        }
        if let Some(closing) = toast.closing {
            if calm || now - closing >= Duration::from_millis(290) {
                notification.set(None);
                return;
            }
            cx.request_animation_frame();
        } else {
            cx.request_rebuild_at(deadline);
        }
        let t = age(cx, Some(toast.born), 0.98);
        let x = t.map_or(0., |t| -235. * (t * 24.).cos() * (-t * 16.).exp());
        let shrink = toast.closing.map_or(1., |closing| {
            (1. - ease_out((now - closing).as_secs_f64() / 0.29)).max(0.01) as f32
        });
        if let Some(t) = t {
            let mut art = Drawing::default();
            if t < 0.31 {
                for i in 0..6 {
                    let y = 92. + f64::from(i) * 7.;
                    let left = (x + f64::from(i) * 5.).max(0.);
                    line(&mut art, Point::new(left, y), Point::new(left + 34., y), VIOLET, (0.31 - t) * 6.);
                }
            }
            let land = t - 0.12;
            if (0. ..0.6).contains(&land) {
                for (i, x) in [34., 64., 219.].into_iter().enumerate() {
                    puff(&mut art, Point::new(x, 136.), 12., land / 0.6, i);
                }
                shards(&mut art, Point::new(130., 110.), land);
            }
            cx.draw(art);
            word(cx, &ZUZA, Point::new(87., 57.), 114., land, 0.84);
        }
        row(cx).absolute(23., 83.).translate(x as f32, 0.).width(218.).height(53.).radius(13.).background(PAPER)
            .border(2.8, INK).padding_left(11).gap(6).align(Align::Center).scale(shrink, shrink).opacity(shrink)
        + |cx|
        {
            text(cx, "✓").font_size(18).weight(800).color(PINK);
            text(cx, "Saved successfully!").font_size(13).weight(750).grow(1.).color(INK);
            if button_base(cx, "Dismiss toast").width(43.).height(44.).align(Align::Center)
                .justify(Justify::Center).children(|cx| {
                text(cx, "×").font_size(20).color(VIOLET);
            }).response.clicked()
            {
                notification.set(Some(Toast {
                    closing: Some(now),
                    ..toast
                }));
                cx.request_rebuild();
            }
        };
    };
}
