use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{burst, ease_out, ellipse, line, puff},
};
use plico::{
    ValueChannel,
    drawing::{BezPath, Drawing, Point},
};
use plico_tree::prelude::*;

#[cfg(feature = "lettering")]
static SHU: plico::ImageAsset = plico::ImageAsset::new(include_bytes!("../assets/shu.webp"));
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

#[derive(Clone, PartialEq)]
struct Track {
    x: f64,
    speed: f64,
    focused: bool,
    trail: Trail,
}

/// Percentage slider with a 0–100 range and unit steps.
#[rustfmt::skip]
pub fn speed_slider<'a>(label: &'a str, value: &'a mut f64) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let mut changed = false;
        let now = ui.now();
        let initial = (*value / 100.).clamp(0., 1.) as f32;
        ui.local(
            || (Trail::default(), ValueChannel::new(initial)),
            |(trail, motion), ui| {
                crate::artwork(ui, [16., 68., 232., 83.], |ui| {
                    let response = slider(label, value, 0. ..=100.).step(1.).unstyled().channel_inset(14.)
                        .absolute(16., 97.).size(232., 54.).show(ui);
                    changed = response.changed();
                    let calm = ui.reduced_motion();
                    let animation = Animation::spring(SpringOptions::physical(420., 30.));
                    let (position, moving) =
                        motion.sample(now, (*value / 100.) as f32, animation, calm);
                    let speed = f64::from(motion.velocity());
                    let x = LEFT + (RIGHT - LEFT) * f64::from(position.clamp(0., 1.));
                    if calm {
                        *trail = Trail::default();
                    } else {
                        trail.sample(now, x, speed, response.pressed());
                    }
                    ui.request_animation_frame_if(moving || !trail.clouds.is_empty() || trail.swipe.is_some());

                    canvas(
                        Track {
                            x,
                            speed,
                            focused: response.focused(),
                            trail: trail.clone(),
                        },
                        paint_track,
                    ).absolute(0., 0.).size(264., 218.).show(ui);

                    column().absolute(-24., 68.).translate(x as f32, 0.).size(48., 25.).radius(9.).background(PAPER)
                        .border(2.4, if response.focused() { PINK } else { INK }).center()
                        .child(fmt!("{:.0}%", *value).font_size(13.).weight(800).color(INK)).show(ui);
                    #[cfg(feature = "lettering")]
                    if let Some(swipe) = trail.swipe {
                        let age = now.saturating_sub(swipe.start).as_secs_f64();
                        let w = (101. * ease_out(age * 19.) * (1. - (age / 0.53).powi(3))) as f32;
                        if w > 1. {
                            let left = (swipe.x as f32 - w / 2.).clamp(0., 264. - w);
                            image(&SHU).absolute(left, 13.).size(w, w * 266. / 520.).show(ui);
                        }
                    }
                });
            },
        );
        changed
    })
}

#[rustfmt::skip]
fn paint_track(track: &Track, frame: CanvasFrame, draw: &mut Drawing) -> bool {
    let Track { x, speed, focused, trail } = track;
    let (x, speed) = (*x, *speed);
    let rail = Color::Literal(0x8f8df7);
    let start = Point::new(18., TRACK_Y);
    let end = Point::new(246., TRACK_Y);
    line(draw, start, end, INK, 15.);
    line(draw, Point::new(20., TRACK_Y), Point::new(244., TRACK_Y), PAPER, 10.);
    line(draw, Point::new(20., TRACK_Y), Point::new(x, TRACK_Y), rail, 10.);
    trail.draw(draw, frame.now);
    let stretch = (speed.abs() * 0.3).min(1.35);
    let center = Point::new(x - 8. * speed.signum() * stretch, TRACK_Y);
    let thumb = ellipse(center, 13. + 11. * stretch, 13. / (1. + stretch).sqrt());
    draw.fill(thumb.clone(), PAPER);
    draw.stroke(thumb, if *focused { VIOLET } else { INK }, 2.8);
    let tip = super::effects::polygon([
        Point::new(x - 5., 92.),
        Point::new(x + 5., 92.),
        Point::new(x, 100.),
    ]);
    draw.fill(tip, INK);
    !trail.clouds.is_empty() || trail.swipe.is_some()
}
