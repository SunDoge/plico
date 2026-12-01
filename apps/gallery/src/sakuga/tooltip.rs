//! Speech tooltip based on Sakuga VFX's tooltip.js and core.js.
use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{Smoke, ease_out, ellipse, point, polygon, sample_spring},
    stage,
};
use plico::{
    drawing::{Affine, Drawing, Point, Rect, Shape},
    prelude::*,
    widgets::InstantTooltip,
};
use std::time::Duration;

const TIP: &str = "Helpful hint!";
const WIDTH: f64 = 135.;
const HEIGHT: f64 = 50.;
const SIZE: f64 = 42.;
const GAP: u16 = 16;
const EXIT_MS: u16 = 800;
static KACHI: plico::SvgAsset = plico::svg_asset!("../../assets/sakuga/kachi-hollow.svg");

#[component]
#[rustfmt::skip]
pub(crate) fn speech_tooltip(cx: &mut UiContext) {
    let impulse = cx.state(|| None::<Duration>);
    stage(cx) + |cx| {
        column(cx).absolute(111., 130.).width(SIZE as f32).height(SIZE as f32) + |cx| {
            tooltip(cx, TIP).instant(
                InstantTooltip {
                    gap: GAP,
                    exit_ms: EXIT_MS,
                },
                |cx| {
                    button_base(cx, "Help").width(SIZE as f32).height(SIZE as f32)
                        .cursor(plico::CursorStyle::Pointer).align(Align::Center).justify(Justify::Center)
                        .children(|cx| {
                        let pressed = cx.pressed();
                        let spring = SpringOptions {
                            stiffness: 520.,
                            damping: 15.,
                            ..Default::default()
                        };
                        let y = cx.spring("help press", if pressed { 0.78 } else { 1. }, spring);
                        let x = 1. + (1. - y) * 0.3;
                        let pulse = super::effects::age(cx, impulse.get(), 0.76).map_or(0., |t| {
                            spring.physics().sample(0., 2., t).0 as f32
                        });
                        help_face(cx, x - pulse * 0.3, y + pulse);
                    });
                },
                |cx, open| {
                    speech_bubble(cx, open, &impulse);
                },
            );
        };
    };
}

#[component]
#[rustfmt::skip]
fn help_face(cx: &mut UiContext, x: f32, y: f32) {
    let focused = cx.focus_visible();
    let center = Point::new(21., 21.);
    let pose = Affine::translate((21., 21.))
        * Affine::scale_non_uniform(f64::from(x), f64::from(y))
        * Affine::translate((-21., -21.));
    let mut art = Drawing::default();
    art.fill(pose * ellipse(Point::new(25., 26.), 21., 21.), LAVENDER);
    art.fill(pose * ellipse(center, 21., 21.), INK);
    art.fill(pose * ellipse(center, 17.8, 17.8), PAPER);
    if focused {
        art.stroke(pose * ellipse(center, 25.25, 25.25), PINK, 2.5);
    }
    cx.draw(art);
    text(cx, "?").font_size(15).weight(900).color(INK).scale(y, y);
}

#[derive(Clone, Copy, PartialEq)]
struct BubbleMotion {
    active: bool,
    start: Duration,
    position: f64,
    velocity: f64,
    effects: Option<(Duration, f64)>,
}

impl BubbleMotion {
    fn sample(self, now: Duration) -> (f64, f64) {
        let target = f64::from(self.active);
        sample_spring(
            [self.position, self.velocity],
            [460., if self.active { 15. } else { 34. }],
            target,
            now.saturating_sub(self.start).as_secs_f64().min(1.4),
        )
    }
}

#[component]
#[rustfmt::skip]
fn speech_bubble(cx: &mut UiContext, open: bool, impulse: &plico::LocalState<Option<Duration>>) {
    let now = cx.now();
    let calm = cx.display_preferences().reduce_motion;
    let motion = cx.state(|| BubbleMotion {
        active: false,
        start: now,
        position: 0.,
        velocity: 0.,
        effects: None,
    });
    let mut sample = motion.get();
    if sample.active != open {
        (sample.position, sample.velocity) = sample.sample(now);
        sample.start = now;
        sample.active = open;
        if open && !calm {
            impulse.set(Some(now));
        }
        motion.set(sample);
    }
    let scale = if calm {
        f64::from(open)
    } else {
        let (scale, velocity) = sample.sample(now);
        let target = f64::from(open);
        if (scale - target).abs() > 0.0005 || velocity.abs() > 0.01 || now == sample.start {
            cx.request_animation_frame();
            scale.max(0.)
        } else {
            target
        }
    };
    let launch = sample.start + Duration::from_millis(120);
    if open && !calm && now < launch {
        cx.request_rebuild_at(launch);
    }
    if open && !calm && now >= launch && sample.effects.is_none_or(|(at, _)| at < launch) {
        sample.effects = Some((launch, sample.sample(launch).0));
        motion.set(sample);
    }
    column(cx).position(Position::Relative).width(WIDTH as f32).height(HEIGHT as f32) + |cx| {
        if scale > 0.003 {
            bubble_face(cx, scale);
        }
        if !calm
            && let Some((at, scale_at_launch)) = sample.effects
            && let Some(t) = super::effects::age(cx, Some(at), 0.8)
        {
            bubble_effects(cx, t, scale_at_launch);
        }
    };
}

fn bubble_pose(scale: f64) -> Affine {
    Affine::translate((WIDTH / 2., HEIGHT * 1.2))
        * Affine::scale(scale)
        * Affine::rotate(((1. - scale) * -10.).to_radians())
        * Affine::translate((-WIDTH / 2., -HEIGHT * 1.2))
}

#[component]
#[rustfmt::skip]
fn bubble_face(cx: &mut UiContext, scale: f64) {
    let pose = bubble_pose(scale);
    let mut art = Drawing::default();
    let rect = Rect::new(0., 0., WIDTH, HEIGHT);
    let rim = rect.to_rounded_rect(13.).to_path(0.05);
    art.fill(pose * Affine::translate((6., 7.)) * rim.clone(), LAVENDER);
    let center = WIDTH / 2.;
    art.fill(
        pose * polygon([
            Point::new(center - 9., HEIGHT - 1.),
            Point::new(center + 9., HEIGHT - 1.),
            Point::new(center, HEIGHT + 12.),
        ]),
        INK,
    );
    art.fill(pose * rim, INK);
    art.fill(pose * rect.inset(-3.2).to_rounded_rect(9.8).to_path(0.05), PAPER);
    art.fill(
        pose * polygon([
            Point::new(center - 6., HEIGHT - 4.5),
            Point::new(center + 6., HEIGHT - 4.5),
            Point::new(center, HEIGHT + 4.),
        ]),
        PAPER,
    );
    cx.draw(art);
    let label = pose * Point::new(WIDTH / 2., HEIGHT / 2.);
    column(cx).absolute(
        (label.x - WIDTH / 2.) as f32,
        (label.y - HEIGHT / 2.) as f32,
    ).width(WIDTH as f32).height(HEIGHT as f32).scale(scale as f32, scale as f32).align(Align::Center)
        .justify(Justify::Center) + |cx|
    {
        text(cx, TIP).no_wrap().font_size(16).weight(800).color(INK);
    };
}

#[component]
#[rustfmt::skip]
fn bubble_effects(cx: &mut UiContext, t: f64, launch_scale: f64) {
    let bounds = bubble_pose(launch_scale).transform_rect_bbox(Rect::new(0., 0., WIDTH, HEIGHT));
    let center = bounds.center();
    let mut art = Drawing::default();
    for (i, (x, y, vx, vy, size, lobes, life)) in [
        (bounds.x0 - 8., center.y - 12., -14., -10., 8., 4, 0.8),
        (bounds.x1 + 10., center.y + 12., 14., -6., 8., 4, 0.8),
        (bounds.x0 - 4., center.y + 22., -10., -18., 5., 3, 0.6),
    ].into_iter().enumerate()
    {
        Smoke {
            size,
            lobes,
            life,
            velocity: [vx, vy],
        }.draw(&mut art, Point::new(x, y), t, i as u32 + 1);
    }
    if t < 0.5 {
        let k = t / 0.5;
        let ring = ellipse(Point::new(WIDTH / 2., HEIGHT + f64::from(GAP) - 3.), 22. * (0.3 + ease_out(k)),
            5. * (0.3 + ease_out(k)));
        let width = 3. * (1. - k);
        art.stroke(ring.clone(), VIOLET, width + 2.4);
        if width > 0.3 {
            art.stroke(ring, PAPER, width);
        }
        let origin = Point::new(bounds.x1 - 2., bounds.y0 - 6.);
        let start = 5. + 20. * ((k - 0.4) / 0.6).clamp(0., 1.).powi(3);
        let tip = 5. + 20. * ease_out(k / 0.5);
        if tip - start >= 0.6 {
            let half = 0.07 + 2.2 / (tip + 8.);
            for angle in [-1.36, -1., -0.64] {
                art.fill(
                    polygon([
                        point(origin, start, angle),
                        point(origin, tip, angle - half),
                        point(origin, tip, angle + half),
                    ]),
                    PINK,
                );
            }
        }
    }
    column(cx).absolute(0., 0.).width(WIDTH as f32).height(HEIGHT as f32).children(|cx| cx.draw(art));
    let (scale, _) = sample_spring([0.2, 0.], [520., 17.], 1., t);
    let factor = 96. / 520. * scale * (1. - ((t / 0.8 - 0.86) / 0.14).clamp(0., 1.).powi(3));
    let w = (568. * factor) as f32;
    let h = (343. * factor) as f32;
    let x = (center.x + 6. + (t * 31.).sin() * 0.8) as f32;
    let y = (center.y - 46. + (t * 27.).cos() * 0.8) as f32;
    let rot = (-0.08 + (t * 6.).sin() * 0.03).to_degrees() as f32;
    column(cx).absolute(x - w / 2., y - h / 2.).width(w).height(h) + |cx| {
        svg(cx, &KACHI).size(w, h).rotate(rot);
    };
}
