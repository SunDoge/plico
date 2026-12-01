use super::{LAVENDER, PAPER, VIOLET};
use plico::{
    Color,
    drawing::{Affine, BezPath, Drawing, Point},
};
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) fn point(center: Point, radius: f64, angle: f64) -> Point {
    Point::new(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
    )
}

pub(super) fn polygon(points: impl IntoIterator<Item = Point>) -> BezPath {
    let mut path = BezPath::new();
    for p in points {
        if path.elements().is_empty() {
            path.move_to(p);
        } else {
            path.line_to(p);
        }
    }
    path.close_path();
    path
}

pub(super) fn ellipse(center: Point, rx: f64, ry: f64) -> BezPath {
    let mut path = BezPath::new();
    let k = 0.552_284_75;
    let (x, y) = (center.x, center.y);
    path.move_to((x + rx, y));
    path.curve_to((x + rx, y + k * ry), (x + k * rx, y + ry), (x, y + ry));
    path.curve_to((x - k * rx, y + ry), (x - rx, y + k * ry), (x - rx, y));
    path.curve_to((x - rx, y - k * ry), (x - k * rx, y - ry), (x, y - ry));
    path.curve_to((x + k * rx, y - ry), (x + rx, y - k * ry), (x + rx, y));
    path.close_path();
    path
}

pub(super) fn burst(draw: &mut Drawing, center: Point, radius: f64, age: f64) {
    if !(0. ..0.48).contains(&age) {
        return;
    }
    let t = age / 0.48;
    let r = radius * (0.52 + 0.48 * ease_out(t));
    let path = polygon((0..34).map(|i| {
        let tip = if i % 2 == 0 {
            0.82 + ((i * 7) % 11) as f64 * 0.025
        } else {
            0.54
        };
        point(center, r * tip, TAU * f64::from(i) / 34.)
    }));
    draw.fill_with_opacity(path.clone(), LAVENDER, (1. - t).powi(2) as f32);
    draw.stroke(path, VIOLET, 2.1 * (1. - t).powi(2));
}

pub(super) fn puff(draw: &mut Drawing, center: Point, radius: f64, life: f64, seed: usize) {
    let fade = (1. - life).clamp(0., 1.);
    let center = Point::new(center.x, center.y - radius * life);
    let size = radius * (0.55 + 0.65 * ease_out(life));
    let mut cloud = BezPath::new();
    let mut previous_end = Point::ZERO;
    let mut lobes = [(Point::ZERO, 0.); 6];
    for (i, lobe) in lobes.iter_mut().enumerate() {
        let angle = i as f64 * TAU / 6. - FRAC_PI_2;
        let p = point(center, size * 0.62, angle);
        *lobe = (
            Point::new(p.x, center.y + (p.y - center.y) * 0.66),
            size * (0.52 + ((seed + i * 3) % 5) as f64 * 0.065),
        );
    }
    for (i, (p, r)) in lobes.into_iter().enumerate() {
        let angle = i as f64 * TAU / 6. - FRAC_PI_2;
        let a = point(p, r, angle - 1.12);
        let b = point(p, r * 1.33, angle - 0.76);
        let c = point(p, r * 1.33, angle + 0.76);
        let d = point(p, r, angle + 1.12);
        if i == 0 {
            cloud.move_to(a);
        } else {
            let valley = a.midpoint(previous_end).lerp(center, 0.12);
            cloud.quad_to(valley, a);
        }
        cloud.curve_to(b, c, d);
        previous_end = d;
    }
    cloud.close_path();
    draw.fill_with_opacity(cloud.clone(), LAVENDER, fade as f32);
    let shine = ellipse(
        Point::new(center.x - size * 0.13, center.y - size * 0.28),
        size * 0.78,
        size * 0.41,
    );
    draw.fill_with_opacity(shine, PAPER, fade as f32);
    draw.stroke(cloud, VIOLET, 1.8 * fade);
}

pub(super) fn shards(draw: &mut Drawing, center: Point, age: f64) {
    for i in 0..11 {
        let t = age / (0.64 + f64::from(i % 4) * 0.08);
        if !(0. ..1.).contains(&t) {
            continue;
        }
        let angle = TAU * f64::from(i) / 11. - 0.21;
        let mut p = Point::new(center.x + 74. * angle.cos(), center.y + 33. * angle.sin());
        p = point(p, t * (37. + f64::from(i % 4) * 11.), angle);
        p.y += age * age * 112.;
        let r = (3.5 + f64::from(i % 3) * 1.4) * (1. - t);
        let chip = polygon([
            point(p, r * 1.5, angle + age * 3.),
            point(p, r * 0.65, angle + 1.7),
            point(p, r * 1.35, angle + 3.1),
            point(p, r * 0.8, angle + 4.6),
        ]);
        draw.fill_with_opacity(chip.clone(), LAVENDER, (1. - t) as f32);
        draw.stroke(chip, VIOLET, 1.6 * (1. - t));
    }
}

pub(super) fn line(draw: &mut Drawing, start: Point, end: Point, color: Color, width: f64) {
    let mut path = BezPath::new();
    path.move_to(start);
    path.line_to(end);
    draw.stroke(path, color, width);
}

pub(super) fn ease_out(t: f64) -> f64 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

use super::PINK;
use plico::{ImageAsset, UiContext, prelude::*};
use std::time::Duration;

pub(super) static ZUZA: ImageAsset =
    ImageAsset::new(include_bytes!("../../assets/sakuga/zuza.webp"));
pub(super) static PON: ImageAsset = ImageAsset::new(include_bytes!("../../assets/sakuga/pon.webp"));
pub(super) static GOGO: ImageAsset =
    ImageAsset::new(include_bytes!("../../assets/sakuga/gogo.webp"));
pub(super) static DON: ImageAsset = ImageAsset::new(include_bytes!("../../assets/sakuga/don.webp"));

pub(super) fn age(cx: &mut UiContext, start: Option<Duration>, length: f64) -> Option<f64> {
    if cx.display_preferences().reduce_motion {
        return None;
    }
    let age = cx.now().saturating_sub(start?).as_secs_f64();
    if age >= length {
        return None;
    }
    cx.request_animation_frame();
    Some(age)
}

pub(super) fn ticks(draw: &mut Drawing, p: Point, time: f64, direction: f64) {
    if !(0. ..0.5).contains(&time) {
        return;
    }
    let phase = time / 0.5;
    let start = 6. + 12. * phase.powi(2);
    let end = start + 14. * ease_out(phase * 4.) * (1. - phase);
    for i in -1..=1 {
        let angle = direction + f64::from(i) * 0.43;
        draw.fill_with_opacity(
            polygon([
                point(p, start, angle),
                point(p, end, angle - 0.13),
                point(p, end, angle + 0.13),
            ]),
            PINK,
            (1. - phase) as f32,
        );
    }
}

pub(super) fn glint(draw: &mut Drawing, center: Point, age: f64) {
    if !(0. ..0.4).contains(&age) {
        return;
    }
    let r = (age / 0.4 * std::f64::consts::PI).sin() * 9.;
    draw.fill(
        polygon((0..8).map(|i| {
            point(
                center,
                if i % 2 == 0 { r } else { r * 0.22 },
                f64::from(i) * TAU / 8.,
            )
        })),
        PINK,
    );
}

pub(super) fn star(center: Point, radius: f64) -> BezPath {
    polygon((0..10).map(|i| {
        point(
            center,
            radius * if i % 2 == 0 { 1. } else { 0.47 },
            f64::from(i) * TAU / 10. - FRAC_PI_2,
        )
    }))
}

#[component]
#[rustfmt::skip]
pub(super) fn word(
    cx: &mut UiContext,
    asset: &ImageAsset,
    center: Point,
    size: f32,
    age: f64,
    life: f64,
) {
    let t = age / life;
    if !(0. ..1.).contains(&t) {
        return;
    }
    let settle = 0.55 + 0.45 * ease_out(age * 9.) + 0.16 * (-age * 6.).exp() * (age * 28.).sin();
    let width = size * settle as f32;
    let height = width * 0.58;
    column(cx).absolute(center.x as f32 - width / 2., center.y as f32 - height / 2.).width(width).height(height)
        .opacity((1. - ((t - 0.7) / 0.3).clamp(0., 1.).powi(2)) as f32) + |cx|
    {
        image(cx, asset).size(width, height);
    };
}

// Sakuga's semi-implicit spring uses steps of at most eight milliseconds.
// Replay those steps from the activation time so captures and refresh rates agree.
pub(super) fn sample_spring(
    [mut value, mut velocity]: [f64; 2],
    [k, damping]: [f64; 2],
    target: f64,
    t: f64,
) -> (f64, f64) {
    const STEP: f64 = 0.008;
    let steps = (t / STEP).floor() as usize;
    let mut step = |dt| {
        velocity += (-k * (value - target) - damping * velocity) * dt;
        value += velocity * dt;
    };
    for _ in 0..steps {
        step(STEP);
    }
    step(t - STEP * steps as f64);
    (value, velocity)
}

// Seed the original random ranges from the activation, so replay and capture agree.
pub(super) fn effect_random(seed: u32, index: u32) -> f64 {
    let mut bits = seed
        .wrapping_mul(0x243f_6a88)
        .wrapping_add(index)
        .wrapping_mul(0x9e37_79b9);
    bits = (bits ^ (bits >> 16)).wrapping_mul(0x85eb_ca6b);
    f64::from(bits ^ (bits >> 13)) / f64::from(u32::MAX)
}

pub(super) struct Smoke {
    pub size: f64,
    pub lobes: u32,
    pub life: f64,
    pub velocity: [f64; 2],
}

impl Smoke {
    pub(super) fn draw(&self, draw: &mut Drawing, center: Point, t: f64, seed: u32) {
        if !(0. ..self.life).contains(&t) {
            return;
        }
        let k = t / self.life;
        let growth = (t / 0.22).min(1.) - 1.;
        let grow = 1. + 2.70158 * growth.powi(3) + 1.70158 * growth.powi(2);
        let die = 1. - ((k - 0.55) / 0.45).clamp(0., 1.).powi(3);
        let drift = ease_out(k);
        let mut silhouette = BezPath::new();
        let mut ripples = BezPath::new();
        let size = self.size;
        let core_radius = size * grow * die * (1. + (t * 9.).sin() * 0.05);
        for i in 0..=self.lobes {
            let random = |j: u32| effect_random(seed, 5 * i + j);
            let (angle, dist, radius, phase, speed) = if i == 0 {
                (0., 0., size, 0., 1.)
            } else {
                (
                    f64::from(i - 1) * TAU / f64::from(self.lobes) + random(0) * 0.6,
                    (0.25 + 0.65 * random(1)) * size,
                    (0.55 + 0.45 * random(2)) * size,
                    random(3) * TAU,
                    0.6 + 0.7 * random(4),
                )
            };
            let mut p = point(center, dist * (0.5 + drift * 0.9), angle + t * 0.9 * speed);
            p.x += drift * self.velocity[0] * self.life;
            p.y += drift * (self.velocity[1] * self.life - 5. * speed);
            let r = radius * grow * die * (1. + (t * 9. + phase).sin() * 0.05);
            if r > 0.3 {
                silhouette.extend(ellipse(p, r, r).elements().iter().copied());
            }
            if size > 6.5 && r > 3. {
                ripples.move_to(point(p, r, -2.7));
                for j in 1..=12 {
                    ripples.line_to(point(p, r, -2.7 + f64::from(j) * 2.2 / 12.));
                }
            }
        }
        draw.stroke(silhouette.clone(), VIOLET, 3.);
        draw.fill(silhouette.clone(), LAVENDER);
        draw.clip(silhouette.clone(), |draw| {
            draw.fill(
                Affine::translate((core_radius * 0.15, -core_radius * 0.39)) * silhouette,
                PAPER,
            );
            draw.stroke(ripples, VIOLET, 1.125);
        });
    }
}
