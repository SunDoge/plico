use super::super::{
    LAVENDER, PAPER, PINK, VIOLET,
    effects::{ease_out, effect_random, line, point, polygon},
};
use plico::drawing::{Affine, BezPath, Drawing, Point};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub(super) fn slash(
    draw: &mut Drawing,
    origin: Point,
    length: f64,
    angle: f64,
    thickness: f64,
    phase: f64,
) {
    if !(0. ..1.).contains(&phase) {
        return;
    }
    let head = ease_out(phase / 0.42);
    let tail = ((phase - 0.22) / 0.78).clamp(0., 1.).powi(3);
    if head - tail < 0.01 {
        return;
    }
    let radius = length * 0.9;
    let center = point(origin, -radius * 0.86, angle - FRAC_PI_2);
    let crescent = |width| {
        let edge = |i, inner| {
            let q = f64::from(i) / 26.;
            let a = angle - FRAC_PI_2 - 0.62 + 1.24 * (tail + (head - tail) * q);
            let r = if inner {
                radius - width * (q * PI).sin().powf(0.7)
            } else {
                radius
            };
            point(center, r, a)
        };
        polygon(
            (0..=26)
                .map(|i| edge(i, false))
                .chain((0..=26).rev().map(|i| edge(i, true))),
        )
    };
    let path = crescent(thickness);
    draw.fill(path.clone(), PINK);
    draw.fill(crescent(thickness * 0.42), PAPER);
    draw.stroke(path, VIOLET, 1.3);
}

pub(super) fn speed_lines(draw: &mut Drawing, center: Point, t: f64, seed: u32) {
    if t >= 0.3 {
        return;
    }
    let direction = 2.75_f64;
    for i in 0_u32..6 {
        let random = |j: u32| effect_random(seed, 4 * i + j);
        let offset = (random(0) * 2. - 1.) * 14.;
        let length = 60. * (0.5 + random(1) * 0.8);
        let delay = random(2) * 0.25;
        let k = ((t / 0.3 - delay) / (1. - delay)).clamp(0., 1.);
        if k > 0. {
            let origin = point(center, offset, direction + FRAC_PI_2);
            let tail = k.powi(3);
            line(
                draw,
                point(origin, length * tail * 1.4, direction),
                point(origin, length * (0.2 + ease_out(k) * 1.2), direction),
                VIOLET,
                (1. + random(3) * 1.6) * (1. - tail),
            );
        }
    }
}

pub(super) fn crystal_shards(draw: &mut Drawing, center: Point, t: f64, seed: u32) {
    for i in 0_u32..6 {
        let random = |j| effect_random(seed, 24 + 15 * i + j);
        let life = 0.75 * (0.7 + 0.3 * random(0));
        if t >= life {
            continue;
        }
        let a = -FRAC_PI_2 + (random(1) - 0.5) * TAU;
        let v = 190. * (0.5 + 0.65 * random(2));
        let k = ((t / life - 0.6) / 0.4).clamp(0., 1.);
        let size = 6. * (0.6 + 0.8 * random(3)) * (1. - k.powi(3));
        let mut origin = point(center, v * t, a);
        origin.y += 260. * t * t;
        let pose = Affine::translate((origin.x, origin.y))
            * Affine::rotate(a + (14. * random(4) - 7.) * t)
            * Affine::scale(size);
        let points = [
            (-1.4, 0.1),
            (-0.6, -0.7),
            (1.2, -0.45),
            (1.5, 0.15),
            (0.4, 0.75),
        ];
        let vertices = points.map(|(x, y)| Point::new(x, y));
        let scaled = std::array::from_fn::<_, 5, _>(|i| {
            let j = 5 + 2 * i as u32;
            Point::new(
                vertices[i].x * (0.8 + random(j) * 0.4),
                vertices[i].y * (0.8 + random(j + 1) * 0.4),
            )
        });
        let chip = polygon(scaled.map(|p| pose * p));
        draw.stroke(chip.clone(), VIOLET, 2.2);
        draw.clip(chip.clone(), |draw| {
            draw.fill(chip.clone(), LAVENDER);
            let offset = 0.45 * size;
            let shade_pose = Affine::translate((origin.x, origin.y))
                * Affine::rotate(a + (14. * random(4) - 7.) * t);
            let shift =
                shade_pose * Affine::translate((-offset * 0.7, -offset)) * shade_pose.inverse();
            draw.fill(shift * chip, PAPER);
        });
        if size > 2.5 {
            line(draw, pose * scaled[1], pose * scaled[4], VIOLET, 0.9);
        }
    }
}

pub(super) fn sparkle(draw: &mut Drawing, center: Point, t: f64) {
    if !(0. ..0.6).contains(&t) {
        return;
    }
    let s = 9. * (t / 0.6 * PI).sin().powf(0.6);
    let q = s * 0.16;
    let pose = Affine::translate((center.x, center.y)) * Affine::rotate((t * 3.).sin() * 0.2);
    let mut path = BezPath::new();
    path.move_to((0., -s));
    path.quad_to((q, -q), (s * 0.7, 0.));
    path.quad_to((q, q), (0., s));
    path.quad_to((-q, q), (-s * 0.7, 0.));
    path.quad_to((-q, -q), (0., -s));
    path.close_path();
    let path = pose * path;
    draw.fill(path.clone(), PAPER);
    draw.stroke(path, PINK, 2.);
}
