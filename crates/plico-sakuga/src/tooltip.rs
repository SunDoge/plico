//! Speech tooltip based on Sakuga VFX's tooltip.js and core.js.
use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{Smoke, ease_out, ellipse, point, polygon, sample_spring},
};
use plico::drawing::{Affine, Drawing, Point, Rect, Shape};
use plico_tree::prelude::*;

const WIDTH: f64 = 135.;
const HEIGHT: f64 = 50.;
const SIZE: f64 = 42.;
const GAP: f64 = 16.;
const PRESS_SPRING: SpringOptions = SpringOptions::physical(520., 15.);
#[cfg(feature = "lettering")]
static KACHI: plico::SvgAsset = plico::svg_asset!("../assets/kachi-hollow.svg");

/// Focusable help trigger with a short speech bubble. Returns true on click.
#[rustfmt::skip]
pub fn speech_tooltip<'a>(label: &'a str, tip: &'a str) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let trigger = button_base(label).size(SIZE as f32, SIZE as f32).center().focus_ring_color(PINK)
            .focus_ring_offset(3.25).track_press();
        with_bubble(ui, trigger, SIZE, tip, |ui, motion| {
            let pressed = ui.current_pressed();
            let y = ui.animate_to(if pressed { 0.78 } else { 1. }, Animation::spring(PRESS_SPRING));
            let x = 1. + (1. - y) * 0.3;
            let pulse = if motion.active && !ui.reduced_motion() {
                let t = ui.now().saturating_sub(motion.start).as_secs_f64();
                if t < 0.76 {
                    ui.request_animation_frame();
                    PRESS_SPRING.physics().sample(0., 2., t).0 as f32
                } else {
                    0.
                }
            } else {
                0.
            };
            canvas([x - pulse * 0.3, y + pulse], help_face).absolute(0., 0.).size(SIZE as f32, SIZE as f32).show(ui);
            column().scale(y).show(ui, |ui| {
                text("?").font_size(15.).weight(900).color(INK).semantic_hidden().show(ui);
            });
        })
    })
}

/// Attach the same bubble to a custom button, preserving its hit area and disabled state.
pub fn speech_tooltip_for<'a>(
    trigger: plico_tree::widgets::Button<'a>,
    width: f32,
    tip: &'a str,
    content: impl FnOnce(&mut Ui<'_>) + 'a,
) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| with_bubble(ui, trigger, f64::from(width), tip, |ui, _| content(ui)))
}

fn with_bubble(
    ui: &mut Ui<'_>,
    trigger: plico_tree::widgets::Button<'_>,
    width: f64,
    tip: &str,
    content: impl FnOnce(&mut Ui<'_>, &BubbleMotion),
) -> bool {
    ui.local(BubbleMotion::default, |motion, ui| {
        let offset = (width - WIDTH) / 2.;
        let bounds = Rect::new(offset, -HEIGHT - GAP, offset + WIDTH, -GAP);
        let (anchor, response) = trigger
            .custom_tooltip(tip, bounds)
            .show_children_id(ui, |ui| content(ui, motion));
        speech_bubble(ui, anchor, motion, tip);
        response.clicked()
    })
}

fn help_face(&[x, y]: &[f32; 2], _: CanvasFrame, art: &mut Drawing) -> bool {
    let center = Point::new(21., 21.);
    let pose = Affine::translate((21., 21.))
        * Affine::scale_non_uniform(f64::from(x), f64::from(y))
        * Affine::translate((-21., -21.));
    art.fill(pose * ellipse(Point::new(25., 26.), 21., 21.), LAVENDER);
    art.fill(pose * ellipse(center, 21., 21.), INK);
    art.fill(pose * ellipse(center, 17.8, 17.8), PAPER);
    false
}

#[derive(Clone, Copy, Default, PartialEq)]
struct BubbleMotion {
    active: bool,
    start: Duration,
    position: f64,
    velocity: f64,
    effects: Option<(Duration, f64)>,
    impulse: Option<Duration>,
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

#[rustfmt::skip]
fn speech_bubble(
    ui: &mut Ui<'_>,
    anchor: plico_tree::NodeId,
    motion: &mut BubbleMotion,
    tip: &str,
) {
    let open = ui.tooltip_open(anchor);
    let now = ui.now();
    let calm = ui.reduced_motion();
    if motion.active != open {
        (motion.position, motion.velocity) = motion.sample(now);
        motion.start = now;
        motion.active = open;
        if open && !calm {
            motion.impulse = Some(now);
        }
    }
    let scale = if calm {
        motion.effects = None;
        motion.impulse = None;
        f64::from(open)
    } else {
        let (scale, velocity) = motion.sample(now);
        let target = f64::from(open);
        if (scale - target).abs() > 0.0005 || velocity.abs() > 0.01 || (open && now == motion.start) {
            ui.request_animation_frame();
            scale.max(0.)
        } else {
            target
        }
    };
    let launch = motion.start + Duration::from_millis(120);
    if open && !calm && now >= launch && motion.effects.is_none_or(|(at, _)| at < launch) {
        motion.effects = Some((launch, motion.sample(launch).0));
    }
    let effect = motion.effects.and_then(|(at, scale)| {
        let age = now.saturating_sub(at).as_secs_f64();
        (age < 0.8).then_some((age, scale))
    });
    if open || scale > 0.003 || effect.is_some() {
        ui.tooltip_layer(anchor, |ui| {
            column().size_full().show(ui, |ui| {
                if scale > 0.003 {
                    canvas(scale, bubble_face).absolute(0., 0.).size(WIDTH as f32, HEIGHT as f32).show(ui);
                    let label = bubble_pose(scale) * Point::new(WIDTH / 2., HEIGHT / 2.);
                    column().absolute(
                        (label.x - WIDTH / 2.) as f32,
                        (label.y - HEIGHT / 2.) as f32,
                    ).size(WIDTH as f32, HEIGHT as f32).scale(scale as f32).center().child(
                            text(tip).wrap(false).font_size(16.).weight(800).color(INK).semantic_hidden()).show(ui);
                }
                if let Some((age, launch_scale)) = effect {
                    bubble_effects(ui, age, launch_scale);
                    ui.request_animation_frame();
                }
            });
        });
    }
}

fn bubble_pose(scale: f64) -> Affine {
    Affine::translate((WIDTH / 2., HEIGHT * 1.2))
        * Affine::scale(scale)
        * Affine::rotate(((1. - scale) * -10.).to_radians())
        * Affine::translate((-WIDTH / 2., -HEIGHT * 1.2))
}

fn bubble_face(&scale: &f64, _: CanvasFrame, art: &mut Drawing) -> bool {
    let pose = bubble_pose(scale);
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
    art.fill(
        pose * rect.inset(-3.2).to_rounded_rect(9.8).to_path(0.05),
        PAPER,
    );
    art.fill(
        pose * polygon([
            Point::new(center - 6., HEIGHT - 4.5),
            Point::new(center + 6., HEIGHT - 4.5),
            Point::new(center, HEIGHT + 4.),
        ]),
        PAPER,
    );
    false
}

fn paint_effects(&(t, launch_scale): &(f64, f64), _: CanvasFrame, art: &mut Drawing) -> bool {
    let bounds = bubble_pose(launch_scale).transform_rect_bbox(Rect::new(0., 0., WIDTH, HEIGHT));
    let center = bounds.center();
    for (i, (x, y, vx, vy, size, lobes, life)) in [
        (bounds.x0 - 8., center.y - 12., -14., -10., 8., 4, 0.8),
        (bounds.x1 + 10., center.y + 12., 14., -6., 8., 4, 0.8),
        (bounds.x0 - 4., center.y + 22., -10., -18., 5., 3, 0.6),
    ]
    .into_iter()
    .enumerate()
    {
        Smoke {
            size,
            lobes,
            life,
            velocity: [vx, vy],
        }
        .draw(art, Point::new(x, y), t, i as u32 + 1);
    }
    if t < 0.5 {
        let k = t / 0.5;
        let ring = ellipse(
            Point::new(WIDTH / 2., HEIGHT + GAP - 3.),
            22. * (0.3 + ease_out(k)),
            5. * (0.3 + ease_out(k)),
        );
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
    false
}

#[rustfmt::skip]
fn bubble_effects(ui: &mut Ui<'_>, t: f64, launch_scale: f64) {
    canvas((t, launch_scale), paint_effects).absolute(0., 0.).size(WIDTH as f32, HEIGHT as f32).show(ui);
    #[cfg(feature = "lettering")]
    lettering(ui, t, launch_scale);
}

#[cfg(feature = "lettering")]
#[rustfmt::skip]
fn lettering(ui: &mut Ui<'_>, t: f64, launch_scale: f64) {
    let center = bubble_pose(launch_scale).transform_rect_bbox(Rect::new(0., 0., WIDTH, HEIGHT)).center();
    let (scale, _) = sample_spring([0.2, 0.], [520., 17.], 1., t);
    let factor = 96. / 520. * scale * (1. - ((t / 0.8 - 0.86) / 0.14).clamp(0., 1.).powi(3));
    let w = (568. * factor) as f32;
    let h = (343. * factor) as f32;
    let x = (center.x + 6. + (t * 31.).sin() * 0.8) as f32;
    let y = (center.y - 46. + (t * 27.).cos() * 0.8) as f32;
    let rot = (-0.08 + (t * 6.).sin() * 0.03).to_degrees() as f32;
    column().absolute(x - w / 2., y - h / 2.).size(w, h).child(svg(&KACHI).size(w, h).rotate(rot)).show(ui);
}
