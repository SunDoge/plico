//! Checkbox timing and impact geometry from Sakuga VFX's checkbox.js and core.js.
mod effects;
mod retained;
pub(crate) use retained::preview;

use super::{
    INK, LAVENDER, PAPER, PINK,
    effects::{Smoke, age, sample_spring},
    stage,
};
use plico::{
    drawing::{Affine, BezPath, Drawing, Point, Rect, Shape},
    prelude::*,
};
use std::time::Duration;

static DOTTED_ZUZA: plico::SvgAsset = plico::svg_asset!("../../assets/sakuga/zuza-dotted.svg");

const CENTER: Point = Point::new(67., 116.);
const FACE_SPRING: [f64; 2] = [600., 13.];
const WORD_SPRING: [f64; 2] = [520., 17.];

#[derive(Clone, Copy, PartialEq)]
struct Change {
    at: Duration,
    checked: bool,
    sequence: u32,
    previous_reveal: f64,
    velocity: f64,
}

#[component]
#[rustfmt::skip]
pub(crate) fn slash_checkbox(cx: &mut UiContext, label: &str, checked: &mut bool) {
    let change = cx.state(|| None::<Change>);
    let impacts = cx.state(Vec::<Change>::new);
    let now = cx.now();
    let calm = cx.display_preferences().reduce_motion;
    stage(cx) + |cx| {
        checkbox_base(cx, label, checked).focus_ring(false).absolute(48., 93.).width(168.).height(46.)
            .children(|cx, response| {
            if response.changed() && !calm {
                let next = Change::next(change.get(), response.checked(), now);
                change.set(Some(next));
                impacts.update(|active| active.push(next));
            }
            let focus = cx.focus_visible();
            let (scale, reveal) = if let Some(change) = change.get()
                .filter(|event| !calm && event.checked == response.checked())
            {
                let elapsed = now.saturating_sub(change.at);
                let s = checkbox_spring(change, elapsed).0;
                let scale = if (s - 1.).abs() < 0.001 { 1. } else { s };
                if elapsed < Duration::from_millis(1000) {
                    cx.request_animation_frame();
                }
                (scale, check_reveal(change, elapsed.as_secs_f64()))
            } else {
                (1., f64::from(response.checked()))
            };
            row(cx).height(46.).width(168.).align(Align::Center).gap(12) + |cx| {
                column(cx).width(38.).height(38.).shrink(0.).children(|cx| {
                    cx.draw(face(scale, reveal, focus));
                });
                text(cx, label).font_size(15).weight(500).color(INK);
            };
        });

        impacts.update(|active| {
            active.retain(|event| {
                !calm && now.saturating_sub(event.at).as_secs_f64() < event.life()
            });
        });
        for event in impacts.read().iter().copied() {
            cx.keyed(u64::from(event.sequence), |cx| impact(cx, event));
        }
    };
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

#[component]
#[rustfmt::skip]
fn impact(cx: &mut UiContext, change: Change) {
    let Some(t) = age(cx, Some(change.at), change.life()) else {
        return;
    };
    let mut art = Drawing::default();
    paint_impact(&mut art, change, t);
    column(cx).absolute(0., 0.).width(264.).height(218.).children(|cx| cx.draw(art));
    if change.checked && t < 0.95 {
        dotted_word(cx, t);
    }
}

#[rustfmt::skip]
fn paint_impact(art: &mut Drawing, change: Change, t: f64) {
    if change.checked {
        effects::slash(art, Point::new(CENTER.x + 8., CENTER.y + 2.), 150., -0.42, 13., t / 0.5);
        effects::slash(art, Point::new(CENTER.x - 6., CENTER.y + 12.), 110., 2.72, 7., t / 0.55);
        effects::speed_lines(art, Point::new(CENTER.x - 34., CENTER.y + 26.), t, change.sequence);
        effects::crystal_shards(art, CENTER, t, change.sequence);
        effects::sparkle(art, Point::new(CENTER.x + 24., CENTER.y - 22.), t - 0.38);
    } else {
        Smoke {
            size: 7.,
            lobes: 3,
            life: 0.4,
            velocity: [0., -18.],
        }.draw(art, CENTER, t, change.sequence);
    }
}

fn face(scale: f64, reveal: f64, focused: bool) -> Drawing {
    let mut art = Drawing::default();
    paint_face(&mut art, scale, reveal, focused);
    art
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

#[component]
#[rustfmt::skip]
fn dotted_word(cx: &mut UiContext, t: f64) {
    let [x, y, w, h, rotation] = word_pose(t);
    column(cx).absolute(x - w / 2., y - h / 2.).width(w).height(h) + |cx| {
        svg(cx, &DOTTED_ZUZA).size(w, h).rotate(rotation);
    };
}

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
