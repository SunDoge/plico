//! Checkbox timing and impact geometry from Sakuga VFX's checkbox.js and core.js.
mod effects;
mod retained;
pub use retained::slash_checkbox;

use super::{
    INK, LAVENDER, PAPER, PINK,
    effects::{Smoke, sample_spring},
};
use plico::drawing::{Affine, BezPath, Drawing, Point, Rect, Shape};
use std::time::Duration;

#[cfg(feature = "lettering")]
static DOTTED_ZUZA: plico::SvgAsset = plico::svg_asset!("../assets/zuza-dotted.svg");

const CENTER: Point = Point::new(67., 116.);
const FACE_SPRING: [f64; 2] = [600., 13.];
#[cfg(feature = "lettering")]
const WORD_SPRING: [f64; 2] = [520., 17.];

#[derive(Clone, Copy, PartialEq)]
struct Change {
    at: Duration,
    checked: bool,
    sequence: u32,
    previous_reveal: f64,
    velocity: f64,
}

impl Change {
    fn next(previous: Option<Self>, checked: bool, now: Duration) -> Self {
        Self {
            at: now,
            checked,
            sequence: previous.map_or(1, |change| change.sequence.wrapping_add(1)),
            previous_reveal: previous.map_or(f64::from(!checked), |change| {
                check_reveal(change, now.saturating_sub(change.at).as_secs_f64())
            }),
            velocity: previous.map_or(0., |change| {
                checkbox_spring(change, now.saturating_sub(change.at)).1
            }),
        }
    }

    fn life(self) -> f64 {
        if self.checked { 0.98 } else { 0.4 }
    }
}

fn checkbox_spring(change: Change, elapsed: Duration) -> (f64, f64) {
    if elapsed >= Duration::from_secs(1) {
        return (1., 0.);
    }
    sample_spring(
        [0.68, change.velocity],
        FACE_SPRING,
        1.,
        elapsed.as_secs_f64(),
    )
}

fn paint_impact(art: &mut Drawing, change: Change, t: f64) {
    if change.checked {
        effects::slash(
            art,
            Point::new(CENTER.x + 8., CENTER.y + 2.),
            150.,
            -0.42,
            13.,
            t / 0.5,
        );
        effects::slash(
            art,
            Point::new(CENTER.x - 6., CENTER.y + 12.),
            110.,
            2.72,
            7.,
            t / 0.55,
        );
        effects::speed_lines(
            art,
            Point::new(CENTER.x - 34., CENTER.y + 26.),
            t,
            change.sequence,
        );
        effects::crystal_shards(art, CENTER, t, change.sequence);
        effects::sparkle(art, Point::new(CENTER.x + 24., CENTER.y - 22.), t - 0.38);
    } else {
        Smoke {
            size: 7.,
            lobes: 3,
            life: 0.4,
            velocity: [0., -18.],
        }
        .draw(art, CENTER, t, change.sequence);
    }
}

fn paint_face(art: &mut Drawing, scale: f64, reveal: f64, focused: bool) {
    let pose = Affine::translate((19., 19.))
        * Affine::rotate(((1. - scale) * 20.).to_radians())
        * Affine::scale(scale)
        * Affine::translate((-19., -19.));
    let outline =
        |inset: f64| Rect::new(inset, inset, 38. - inset, 38. - inset).to_rounded_rect(9. - inset);
    art.fill(
        pose * Affine::translate((6., 7.)) * outline(0.).to_path(0.05),
        LAVENDER,
    );
    art.fill(pose * outline(0.).to_path(0.05), INK);
    art.fill(pose * outline(3.2).to_path(0.05), PAPER);
    if focused {
        art.stroke(pose * outline(-4.25).to_path(0.05), PINK, 2.5 * scale);
    }

    // SVG path M3.5 10.5l4.5 4.5 8.5-10 inside a centered 26 px viewBox.
    let [a, b, c] = [
        Point::new(3.5, 10.5),
        Point::new(8., 15.),
        Point::new(16.5, 5.),
    ];
    let distance = (30. * reveal).min(a.distance(b) + b.distance(c));
    if distance > 0. {
        let first = a.distance(b);
        let to_face = pose * Affine::translate((6., 6.)) * Affine::scale(1.3);
        let mut tick = BezPath::new();
        tick.move_to(to_face * a);
        tick.line_to(to_face * a.lerp(b, (distance / first).min(1.)));
        if distance > first {
            tick.line_to(to_face * b.lerp(c, (distance - first) / b.distance(c)));
        }
        art.stroke(tick, INK, 4.6 * 1.3 * scale);
    }
}

fn check_reveal(change: Change, age: f64) -> f64 {
    let x = ((age - 0.08) / 0.24).clamp(0., 1.);
    // Solve CSS cubic-bezier(.2, .9, .3, 1) for x before evaluating y.
    let bezier = |t: f64, a: f64, b: f64| {
        let s = 1. - t;
        3. * s * s * t * a + 3. * s * t * t * b + t.powi(3)
    };
    let (mut low, mut high) = (0., 1.);
    for _ in 0..16 {
        let t = (low + high) / 2.;
        if bezier(t, 0.2, 0.3) < x {
            low = t;
        } else {
            high = t;
        }
    }
    let progress = if x == 0. || x == 1. {
        x
    } else {
        bezier((low + high) / 2., 0.9, 1.)
    };
    change.previous_reveal + (f64::from(change.checked) - change.previous_reveal) * progress
}

#[cfg(feature = "lettering")]
fn word_pose(t: f64) -> [f32; 5] {
    let (scale, _) = sample_spring([0.2, 0.], WORD_SPRING, 1., t);
    let fade = 1. - ((t / 0.95 - 0.86) / 0.14).clamp(0., 1.).powi(3);
    let s = 112. / 520. * scale * fade;
    let (w, h) = ((568. * s) as f32, (335. * s) as f32);
    let x = (CENTER.x + 30. + (t * 31.).sin() * 0.8) as f32;
    let y = (CENTER.y - 62. + (t * 27.).cos() * 0.8) as f32;
    let rotation = (-0.12 + (t * 6.).sin() * 0.03).to_degrees() as f32;
    [x, y, w, h, rotation]
}
