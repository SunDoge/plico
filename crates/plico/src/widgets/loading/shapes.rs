//! Transformed shapes and moving tiles from MyGO plugins/loading/spinners.go.
use super::{LoadingKind, draw::*};
use kurbo::{Affine, BezPath, PathEl, RoundedRect, Shape};

pub(super) fn render(kind: LoadingKind, d: &mut Frame) {
    match kind {
        LoadingKind::Compass => {
            let a = if d.still {
                0.
            } else {
                90. * ease_in_out(d.at(0, 0))
            };
            for i in 0..4 {
                d.capsule(
                    rotate(d.view(16.), a + i as f64 * 90., 8., 8.),
                    8.,
                    2. / 3.,
                    8.,
                    10. / 3.,
                    4. / 3.,
                    1.,
                );
            }
        }
        LoadingKind::Eclipse => eclipse(d),
        LoadingKind::Flip => flip(d),
        LoadingKind::Morph => {
            let (cx, cy) = d.center();
            let side = 0.64 * d.s;
            let r = 0.08 * d.s;
            let (r, a) = if d.still {
                (r, 0.)
            } else {
                let p = d.at(0, 0);
                (
                    frames(p, ease_in_out, &[(0., r), (0.5, side / 2.), (1., r)]),
                    frames(p, ease_in_out, &[(0., 0.), (0.5, 45.), (1., 90.)]),
                )
            };
            d.rounded(
                rotate(Affine::IDENTITY, a, cx, cy),
                cx - side / 2.,
                cy - side / 2.,
                side,
                side,
                r,
                0.,
                1.,
            );
        }
        LoadingKind::Slide => slide(d),
        _ => unreachable!(),
    }
}

fn eclipse(d: &mut Frame) {
    let (cx, cy) = d.center();
    let dot = 0.4 * d.s;
    for i in 0..2 {
        let (x, a, k) = if d.still {
            (i as f64 * 1.5 - 0.75, 1., 1.)
        } else {
            let p = d.at(i, 2);
            (
                frames(p, ease_in_out, &[(0., 0.75), (0.5, -0.75), (1., 0.75)]),
                frames(
                    p,
                    ease_in_out,
                    &[(0., 0.75), (0.25, 1.), (0.5, 0.75), (0.75, 0.5), (1., 0.75)],
                ),
                frames(
                    p,
                    ease_in_out,
                    &[(0., 1.), (0.25, 1.3), (0.5, 1.), (0.75, 0.7), (1., 1.)],
                ),
            )
        };
        d.dot(Affine::IDENTITY, cx + x * dot, cy, dot / 2. * k, a);
    }
}

fn flip(d: &mut Frame) {
    let (cx, cy) = d.center();
    let half = 0.32 * d.s;
    let r = 0.06 * d.s;
    let (ax, ay) = if d.still {
        (0., 0.)
    } else {
        let p = d.at(0, 0);
        (
            frames(p, ease_in_out, &[(0., 0.), (0.5, -180.), (1., -180.)]),
            frames(p, ease_in_out, &[(0., 0.), (0.5, 0.), (1., -180.)]),
        )
    };
    let (sx, cosa) = ax.to_radians().sin_cos();
    let (sy, cosb) = ay.to_radians().sin_cos();
    if (cosa * cosb).abs() < 1e-10 {
        return;
    }
    // CSS perspective(3 * size) rotateX(ax) rotateY(ay). Project the
    // outline after flattening because a perspective transform is non-affine.
    let project = |p: kurbo::Point| {
        let z = -sy * p.x;
        let scale = 1. / (1. - (sx * p.y + cosa * z) / (3. * d.s));
        (cx + cosb * p.x * scale, cy + (cosa * p.y - sx * z) * scale)
    };
    let tile = RoundedRect::new(-half, -half, half, half, r);
    let mut path = BezPath::new();
    kurbo::flatten(tile.path_elements(0.025), 0.025, |el| match el {
        PathEl::MoveTo(p) => path.move_to(project(p)),
        PathEl::LineTo(p) => path.line_to(project(p)),
        PathEl::ClosePath => path.close_path(),
        _ => unreachable!("flattened outline"),
    });
    d.fill(Affine::IDENTITY, path, 1.);
}

fn slide(d: &mut Frame) {
    let dot = 0.34 * d.s;
    let far = 1.588 * dot;
    for (i, rest) in [(far, 0.), (0., 0.), (0., far)].into_iter().enumerate() {
        let (x, y) = if d.still {
            rest
        } else {
            let p = d.at(i, 3);
            (
                frames(
                    p,
                    ease_in_out,
                    &[
                        (0., far),
                        (0.0833, far),
                        (0.25, far),
                        (0.3333, 0.),
                        (0.5, 0.),
                        (0.5833, 0.),
                        (0.75, 0.),
                        (0.8333, far),
                        (1., far),
                    ],
                ),
                frames(
                    p,
                    ease_in_out,
                    &[
                        (0., 0.),
                        (0.0833, far),
                        (0.25, far),
                        (0.3333, far),
                        (0.5, far),
                        (0.5833, 0.),
                        (0.75, 0.),
                        (0.8333, 0.),
                        (1., 0.),
                    ],
                ),
            )
        };
        d.dot(
            Affine::IDENTITY,
            d.x + 0.06 * d.s + dot / 2. + x,
            d.y + 0.06 * d.s + dot / 2. + y,
            dot / 2.,
            1.,
        );
    }
}
