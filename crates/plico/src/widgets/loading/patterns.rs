//! Dot, bar and grid indicators from MyGO plugins/loading/spinners.go at 2b2ff53d.
use super::{draw::*, *};
use kurbo::Affine;

mod motion;
use motion::{blocks, bouncing_dots, gather, leap, ripple, wave};
#[cfg(test)]
mod tests;

const ID: Affine = Affine::IDENTITY;

pub(super) fn render(kind: LoadingKind, d: &mut Frame) {
    use LoadingKind::*;
    match kind {
        Blocks => blocks(d),
        BouncingDots => bouncing_dots(d),
        CircularDots => {
            let dots = [
                (8., 1.5),
                (12.5962, 3.4038),
                (14.5, 8.),
                (12.5962, 12.5962),
                (8., 14.5),
                (3.4038, 12.5962),
                (1.5, 8.),
                (3.4038, 3.4038),
            ];
            for (i, (x, y)) in dots.into_iter().enumerate() {
                d.dot(d.view(16.), x, y, 1.5, d.fade(i, 8, 0.2, 0.6));
            }
        }
        Classic => {
            // The source CSS rotates each bar around a slightly off-center pivot.
            let (cx, cy) = (d.x + 0.52 * d.s, d.y + 0.501 * d.s);
            let (w, h) = (0.24 * d.s, 0.08 * d.s);
            for i in 0..12 {
                let m = translate(rotate(ID, i as f64 * 30., cx, cy), 1.46 * w, 0.);
                d.rounded(
                    m,
                    cx - w / 2.,
                    cy - h / 2.,
                    w,
                    h,
                    (h / 2.).min(6.),
                    0.,
                    d.fade(i, 12, 0.15, 0.5),
                );
            }
        }
        ClassicV2 => {
            for i in 0..8 {
                let m = rotate(d.view(16.), i as f64 * 45., 8., 8.);
                d.capsule(
                    m,
                    8.,
                    2. / 3.,
                    8.,
                    10. / 3.,
                    4. / 3.,
                    d.fade(i, 8, 0.4, 0.5),
                );
            }
        }
        Gather => gather(d),
        Leap => leap(d),
        LinearDots => {
            let dot = 0.1875 * d.s;
            for i in 0..3 {
                let alpha = if d.still {
                    0.75
                } else {
                    frames(d.at(i, 3), linear, &[(0., 1.), (0.6667, 0.5), (1., 1.)])
                };
                d.dot(
                    ID,
                    d.x + dot / 2. + i as f64 * 2. * dot,
                    d.y + d.s / 2.,
                    dot / 2.,
                    alpha,
                );
            }
        }
        Loading => {
            let segments = [
                (12., 6.),
                (10., 10.),
                (6., 12.),
                (2., 10.),
                (0., 6.),
                (2., 2.),
                (6., 0.),
                (10., 2.),
            ];
            for (i, (x, y)) in segments.into_iter().enumerate() {
                let alpha = d.fade(i, 8, 0.2, 0.6);
                for (dx, dy) in [(0., 0.), (2., 0.), (0., 2.), (2., 2.)] {
                    d.rounded(d.view(15.), x + dx, y + dy, 1., 1., 0., 0., alpha);
                }
            }
        }
        Pulse => {
            let (scale, alpha) = if d.still {
                (1., 0.2)
            } else {
                let e = ease_out(d.at(0, 0));
                (0.25 + 0.75 * e, 0.4 * (1. - e))
            };
            let v = d.view(16.);
            d.dot(v, 8., 8., 8. * scale, alpha);
            d.dot(v, 8., 8., 2., 1.);
        }
        Ripple => ripple(d),
        Swirl => {
            let (pad, gap) = (0.0625 * d.s, 0.15625 * d.s);
            let cell = (d.s - 2. * pad - 2. * gap) / 3.;
            for (i, step) in [0, 1, 2, 7, -1, 3, 6, 5, 4].into_iter().enumerate() {
                if step >= 0 {
                    let x = d.x + pad + (i % 3) as f64 * (cell + gap);
                    let y = d.y + pad + (i / 3) as f64 * (cell + gap);
                    d.rounded(
                        ID,
                        x,
                        y,
                        cell,
                        cell,
                        0.0625 * d.s,
                        0.,
                        d.fade(step as usize, 8, 0.2, 0.6),
                    );
                }
            }
        }
        Wave => wave(d),
        _ => unreachable!("indicator belongs to a different loading family"),
    }
}
