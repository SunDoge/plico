use super::{
    INK, LAVENDER, PAPER, PINK, VIOLET,
    effects::{burst, ease_out, ellipse, line, point, polygon, puff, shards},
};
use plico::{
    ImageAsset,
    drawing::{Drawing, Point},
};
use plico_tree::prelude::*;
use std::{f64::consts::FRAC_PI_2, time::Duration};

static DON: ImageAsset = ImageAsset::new(include_bytes!("../../assets/sakuga/don.webp"));

const WIDTH: f32 = 264.;
const HEIGHT: f32 = 218.;
const CENTER: Point = Point::new(132., 119.);

#[rustfmt::skip]
pub(crate) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || None::<Duration>,
        |hit, ui| {
            column().size(WIDTH, HEIGHT).background(PAPER).radius(14.).show(ui, |ui| {
                let now = ui.now();
                let calm = ui.display_preferences().reduce_motion;
                let age = hit.map_or(f64::INFINITY, |start| {
                    now.saturating_sub(start).as_secs_f64()
                });
                let impact = !calm && age < 0.19;
                let complete = hit.is_some() && (calm || (0.36..1.8).contains(&age));
                if !calm && age < 1.25 {
                    ui.request_animation_frame();
                }
                if let Some(start) = hit.filter(|_| complete && !calm) {
                    ui.request_rebuild_at(start + Duration::from_millis(1800));
                }

                canvas(age, |&age, frame, art| {
                    if !frame.reduce_motion {
                        burst(art, CENTER, 107., age);
                    }
                    false
                }).absolute(0., 0.).size(WIDTH, HEIGHT).show(ui);

                let button = button_base("Confirm").size(150., 56.).absolute(57., 91.).radius(15.)
                    .align(Align::Center).justify(Justify::Center).track_press().show_children(ui, |ui| {
                        let pressed = ui.current_pressed() && !calm;
                        let motion = Animation {
                            spring: SpringOptions {
                                stiffness: 520.,
                                damping: 15.,
                                ..Default::default()
                            },
                            ..Animation::SMOOTH
                        };
                        let scale = ui.animate_to(if pressed { 0.55 } else { 1. }, motion);
                        let rebound = if calm || age >= 0.65 {
                            0.
                        } else {
                            (((age - 0.19) * 17.).sin() * (1. - age / 0.65)).max(0.) as f32
                                * 0.2
                        };
                        let h = 52. * (scale + rebound);
                        let w = 148. * (1. + (1. - scale) * 0.22);
                        let (x, y) = ((150. - w) / 2., (56. - h) / 2.);
                        if !impact {
                            box_().absolute(x + 5., y + 6.).size(w, h).radius(15.).background(LAVENDER).show(ui);
                        }
                        box_().absolute(x, y).size(w, h).radius(15.).background(if impact { INK } else { PAPER })
                            .border(3., INK).show(ui);
                        row().height(56.).gap(7.).align(Align::Center).show(ui, |ui| {
                            text("Confirm").font_size(if pressed { 16. } else { 19. }).weight(800)
                                .color(if impact { PAPER } else { INK }).semantic_hidden().show(ui);
                            if complete {
                                text("✓").font_size(20.).weight(800).color(PINK).show(ui);
                            }
                        });
                        pressed
                    });
                if button.clicked() {
                    *hit = Some(now);
                    ui.request_rebuild();
                }
                if !calm && (age < 1.25 || button.inner) {
                    canvas((age, button.inner), |&(age, pressed), _, draw| {
                        foreground(draw, age, pressed);
                        false
                    }).absolute(0., 0.).size(WIDTH, HEIGHT).show(ui);
                    if age < 1.05 {
                        let enter = 0.7
                            + 0.3 * ease_out(age / 0.13)
                            + 0.12 * (age * 26.).sin() * (-age * 6.).exp();
                        let exit = 1. - ((age - 0.87) / 0.18).clamp(0., 1.).powi(3);
                        let w = (146. * enter * exit) as f32;
                        let h = w * 297. / 520.;
                        image(&DON).absolute((WIDTH - w) / 2., 51. - h / 2.).size(w, h).show(ui);
                    }
                }
            });
        },
    );
}

#[rustfmt::skip]
fn foreground(draw: &mut Drawing, age: f64, pressed: bool) {
    if pressed {
        for i in -1..=1 {
            let a = -FRAC_PI_2 + f64::from(i) * 0.39;
            let start = point(Point::new(132., 86.), 8., a);
            draw.fill(
                polygon([
                    start,
                    point(start, 17., a - 0.14),
                    point(start, 17., a + 0.14),
                ]),
                PINK,
            );
        }
    }
    shards(draw, CENTER, age);
    for (i, (dx, dy)) in [(-1., -0.7), (1., -1.), (-1., 0.8), (1., 1.)].into_iter().enumerate()
    {
        let life = age / (0.73 + i as f64 * 0.09);
        if life < 1. {
            puff(draw, Point::new(CENTER.x + dx * (74. + 10. * life), CENTER.y + dy * 28.), 13. + i as f64, life,
                i);
        }
    }
    for i in 0..3 {
        let t = (age - 0.2 - f64::from(i) * 0.09) / (0.93 - f64::from(i) * 0.08);
        if (0. ..1.).contains(&t) {
            let r = (20. - f64::from(i) * 4.) * ease_out(t * 4.) * (1. - t.powi(3));
            let p = Point::new(133. + f64::from(i) * 30. + 12. * t, 86. - 36. * t);
            draw.stroke(ellipse(p, r, r * 0.34), VIOLET, (1. - t) * 2.3);
        }
    }
    if (0.36..0.7).contains(&age) {
        let t = (age - 0.36) / 0.34;
        let p = Point::new(193., 100.);
        for i in 0..4 {
            let angle = f64::from(i) * FRAC_PI_2;
            line(draw, point(p, 2., angle), point(p, 10. * (1. - t), angle), PINK, 2. * (1. - t));
        }
    }
}
