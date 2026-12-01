use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{burst, ease_out, ellipse, line, puff},
};
use plico::{
    ImageAsset,
    drawing::{BezPath, Drawing, Point},
    prelude::*,
};
use std::time::Duration;

static SHU: ImageAsset = ImageAsset::new(include_bytes!("../../assets/sakuga/shu.webp"));
const LEFT: f64 = 30.;
const RIGHT: f64 = 234.;
const TRACK_Y: f64 = 124.;

#[derive(Clone, Copy, PartialEq)]
struct Cloud {
    start: Duration,
    x: f64,
    direction: f64,
    strength: f64,
}

#[derive(Default, Clone, PartialEq)]
struct Trail {
    clouds: Vec<Cloud>,
    last_puff: Option<Duration>,
    peak: f64,
    pressed: bool,
    swipe: Option<Cloud>,
}

impl Trail {
    fn sample(&mut self, now: Duration, x: f64, speed: f64, pressed: bool) {
        self.clouds
            .retain(|cloud| now - cloud.start < Duration::from_millis(720));
        self.swipe = self
            .swipe
            .filter(|swipe| now - swipe.start < Duration::from_millis(530));
        if pressed && !self.pressed {
            self.peak = 0.;
        }
        if pressed && speed.abs() > self.peak.abs() {
            self.peak = speed;
        }
        if self.pressed && !pressed && self.peak.abs() > 1.3 {
            self.swipe = Some(Cloud {
                start: now,
                x,
                direction: self.peak.signum(),
                strength: 1.,
            });
        }
        let interval = Duration::from_secs_f64((0.11 / speed.abs().max(1.)).max(0.045));
        if speed.abs() > 0.35 && self.last_puff.is_none_or(|last| now - last >= interval) {
            self.last_puff = Some(now);
            self.clouds.push(Cloud {
                start: now,
                x,
                direction: speed.signum(),
                strength: (speed.abs() / 2.4).min(1.),
            });
        }
        self.pressed = pressed;
    }

    fn draw(&self, draw: &mut Drawing, now: Duration) {
        for (i, cloud) in self.clouds.iter().enumerate() {
            let age = (now - cloud.start).as_secs_f64();
            let x = cloud.x - cloud.direction * (13. + 33. * age);
            let y = TRACK_Y - 5. - cloud.strength * 14. - age * 24.;
            puff(
                draw,
                Point::new(x, y),
                9. + 12. * cloud.strength,
                age / 0.72,
                i,
            );
            if age < 0.25 {
                let width = (1. - age / 0.25) * 1.7;
                line(
                    draw,
                    Point::new(x, y + 13.),
                    Point::new(x - cloud.direction * (24. + 25. * cloud.strength), y + 13.),
                    VIOLET,
                    width,
                );
            }
        }
        if let Some(swipe) = self.swipe {
            let age = (now - swipe.start).as_secs_f64();
            let t = age / 0.53;
            let x = swipe.x + swipe.direction * (9. + 44. * ease_out(t));
            let length = 34. * (1. - t);
            let mut slash = BezPath::new();
            let tip = x + swipe.direction * length;
            slash.move_to((x - swipe.direction * length, TRACK_Y + 8. * t));
            slash.quad_to((tip, TRACK_Y + 15.), (tip, TRACK_Y - 11.));
            slash.quad_to(
                (x, TRACK_Y + 5.),
                (x - swipe.direction * length, TRACK_Y + 8. * t),
            );
            slash.close_path();
            draw.fill_with_opacity(slash, LAVENDER, (1. - t) as f32);
            burst(
                draw,
                Point::new(swipe.x + swipe.direction * 6., TRACK_Y),
                29.,
                age * 1.7,
            );
        }
    }
}

#[component]
#[rustfmt::skip]
pub(crate) fn speed_slider(cx: &mut UiContext, label: &str, value: &mut f64) {
    let effect = cx.state(Trail::default);
    let now = cx.now();
    let calm = cx.display_preferences().reduce_motion;
    column(cx).width(264.).height(218.).position(Position::Relative).background(PAPER).radius(14.).clip(true) + |cx| {
        let (pressed, focused) = slider_base(cx, label, value, 0. ..=100.).step(1.).width(232.).height(54.)
            .absolute(16., 97.).padding_x(14.).children(|cx, response| (response.pressed(), cx.is_focused()));
        let position = cx.spring(
            "slider.thumb",
            (*value / 100.) as f32,
            SpringOptions {
                stiffness: 420.,
                damping: 30.,
                ..Default::default()
            },
        );
        let speed = if calm { 0. } else { f64::from(cx.velocity("slider.thumb")) };
        let x = LEFT + (RIGHT - LEFT) * f64::from(position.clamp(0., 1.));
        let mut trail = effect.get();
        if calm {
            trail = Trail::default();
        } else {
            trail.sample(now, x, speed, pressed);
        }
        if !trail.clouds.is_empty() || trail.swipe.is_some() {
            cx.request_animation_frame();
        }

        let mut draw = Drawing::default();
        let rail = Color::Literal(0x8f8df7);
        let start = Point::new(18., TRACK_Y);
        let end = Point::new(246., TRACK_Y);
        line(&mut draw, start, end, INK, 15.);
        line(&mut draw, Point::new(20., TRACK_Y), Point::new(244., TRACK_Y), PAPER, 10.);
        line(&mut draw, Point::new(20., TRACK_Y), Point::new(x, TRACK_Y), rail, 10.);
        trail.draw(&mut draw, now);
        let stretch = (speed.abs() * 0.3).min(1.35);
        let center = Point::new(x - 8. * speed.signum() * stretch, TRACK_Y);
        let thumb = ellipse(center, 13. + 11. * stretch, 13. / (1. + stretch).sqrt());
        draw.fill(thumb.clone(), PAPER);
        draw.stroke(thumb, if focused { VIOLET } else { INK }, 2.8);
        let tip = super::effects::polygon([
            Point::new(x - 5., 92.),
            Point::new(x + 5., 92.),
            Point::new(x, 100.),
        ]);
        draw.fill(tip, INK);
        cx.draw(draw);

        let bubble_x = x as f32 - 24.;
        column(cx).width(48.).height(25.).absolute(bubble_x, 68.).radius(9.).background(PAPER)
            .border(2.4, if focused { PINK } else { INK }).align(Align::Center).justify(Justify::Center) + |cx|
        {
            text!(cx, "{:.0}%", *value).font_size(13).weight(800).color(INK);
        };
        if let Some(swipe) = trail.swipe {
            let age = (now - swipe.start).as_secs_f64();
            let w = (101. * ease_out(age * 19.) * (1. - (age / 0.53).powi(3))) as f32;
            if w > 1. {
                let left = (swipe.x as f32 - w / 2.).clamp(0., 264. - w);
                column(cx).absolute(left, 13.) + |cx| {
                    image(cx, &SHU).size(w, w * 266. / 520.);
                };
            }
        }
        effect.set(trail);
    };
}
