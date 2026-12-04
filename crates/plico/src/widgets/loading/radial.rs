//! Circular indicators from MyGO plugins/loading at 2b2ff53d.
use super::{draw::*, *};
use crate::drawing::GradientStop;
use kurbo::{Affine, Arc, BezPath, Point};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

mod detail;
use detail::{clock_hand, radar_beam, trace};

pub(super) fn render(kind: LoadingKind, d: &mut Frame) {
    use LoadingKind::*;
    let rotation = d.spin(false, 0.);
    let v = d.view(24.);
    match kind {
        Arc | Ring | Dual => {
            let sweep = if kind == Ring { 1.6 } else { 1.8 };
            if kind == Ring {
                d.hoop(v, 12., 12., 11.25, 8.75, 0.2);
            }
            d.stroke(v, 12., 12., 10., 2.5, rotation, sweep, 1.);
            if kind == Dual {
                let back = d.spin(true, PI);
                d.stroke(v, 12., 12., 5.5, 2.5, back, 10. / 5.5, 1.);
            }
        }
        Atom => {
            let (x, y) = d.center();
            let r = d.s / 2.;
            d.hoop(Affine::IDENTITY, x, y, r, r - 0.055 * d.s, 1.);
            for i in 0..3 {
                let a = if d.still {
                    PI / 3.
                } else {
                    d.turn(d.at(i, 3), false) * TAU
                };
                if a.cos().abs() >= 1e-4 {
                    let m = scale(
                        rotate(Affine::IDENTITY, i as f64 * 60., x, y),
                        a.cos(),
                        1.,
                        x,
                        y,
                    );
                    d.hoop(m, x, y, r, r - 0.045 * d.s, 1.);
                }
            }
        }
        Cascade => {
            for (i, r) in [10.5, 7., 3.5].into_iter().enumerate() {
                let a = if d.still {
                    0.
                } else {
                    overshoot(d.at(i, 24)) * TAU
                };
                d.stroke(v, 12., 12., r, 2., a, FRAC_PI_2, 1.);
            }
        }
        Clock | Radar => {
            let v = d.view(16.);
            let m = rotate(v, rotation.to_degrees(), 8., 8.);
            if kind == Clock {
                d.dot(v, 8., 8., 8., 0.1);
                d.fill_transformed(m, clock_hand(), 1.);
            } else {
                d.dot(v, 8., 8., 8., 0.2);
                d.hoop(v, 8., 8., 6., 5., 0.2);
                radar_beam(d, m);
                d.dot(v, 8., 8., 2., 1.);
            }
        }
        Orbit | Comet => {
            let (x, y) = d.center();
            let center = Point::new(x, y);
            let orbit = kind == Orbit;
            let r = d.s * if orbit { 0.42 } else { 0.5 };
            let w = d.s * if orbit { 0.0625 } else { 0.12 };
            let angle = if orbit { FRAC_PI_2 } else { -FRAC_PI_2 };
            let sweep = if orbit { PI } else { TAU };
            let mut path = BezPath::new();
            add_arc(&mut path, center, r, angle, sweep, true);
            add_arc(&mut path, center, r - w, angle + sweep, -sweep, false);
            path.close_path();
            let color = d.color;
            let stop = |offset, opacity| GradientStop {
                offset,
                opacity,
                color,
            };
            if orbit {
                d.dot(Affine::IDENTITY, x, y, d.s * 0.125, 1.);
            }
            let stops = [
                stop(0., 0.),
                stop(if orbit { 0.5 } else { 1. }, 1.),
                stop(1., 1.),
            ];
            d.paint
                .transformed(Affine::rotate_about(rotation, center), |paint| {
                    paint.fill_conic(
                        path,
                        center,
                        angle + FRAC_PI_2,
                        if orbit { &stops } else { &stops[..2] },
                    );
                });
            if !orbit {
                d.dot(
                    rotate(Affine::IDENTITY, rotation.to_degrees(), x, y),
                    x,
                    d.y + w / 2.,
                    w / 2.,
                    1.,
                );
            }
        }
        Snake => {
            let (dash, offset) = if d.still {
                (18., 0.)
            } else {
                let p = d.at(0, 0);
                (
                    frames(p, ease_in_out, &[(0., 1.), (0.5, 45.), (1., 45.)]),
                    frames(p, ease_in_out, &[(0., 0.), (0.5, -17.), (1., -62.)]),
                )
            };
            dashes(TAU * 10., dash, 100., offset, |start, end| {
                d.stroke(
                    v,
                    12.,
                    12.,
                    10.,
                    2.5,
                    rotation + start / 10.,
                    (end - start) / 10.,
                    1.,
                );
            });
        }
        Trace => trace(d),
        _ => unreachable!("non-radial loading indicator"),
    }
}

fn add_arc(path: &mut BezPath, center: Point, r: f64, angle: f64, sweep: f64, first: bool) {
    let start = (center.x + r * angle.cos(), center.y + r * angle.sin());
    if first {
        path.move_to(start);
    } else {
        path.line_to(start);
    }
    Arc::new(center, (r, r), angle, sweep, 0.)
        .to_cubic_beziers(0.005, |a, b, c| path.curve_to(a, b, c));
}

fn dashes(length: f64, dash: f64, gap: f64, offset: f64, mut draw: impl FnMut(f64, f64)) {
    let period = dash + gap;
    let mut pos = -offset % period - period;
    while pos < length {
        let from = pos.max(0.);
        let to = (pos + dash).min(length);
        if to > from {
            draw(from, to);
        }
        pos += period;
    }
}
