use super::*;

pub(super) fn blocks(d: &mut Frame) {
    let (cell, gap) = (d.s * 0.8 / 3., d.s * 0.1);
    for row in 0..3 {
        for col in 0..3 {
            let (place, count) = match d.options.sweep {
                Sweep::Rows => (row, 3),
                Sweep::Columns => (col, 3),
                Sweep::Diagonal => (row + col, 5),
            };
            let k = if d.still {
                0.8
            } else {
                frames(
                    d.at(place, count),
                    ease_in_out,
                    &[(0., 1.), (0.35, 0.), (0.7, 1.), (1., 1.)],
                )
            };
            if k > 0. {
                let (x, y) = (
                    d.x + col as f64 * (cell + gap),
                    d.y + row as f64 * (cell + gap),
                );
                d.rounded(
                    scale(ID, k, k, x + cell / 2., y + cell / 2.),
                    x,
                    y,
                    cell,
                    cell,
                    0.0625 * d.s,
                    0.,
                    1.,
                );
            }
        }
    }
}

pub(super) fn bouncing_dots(d: &mut Frame) {
    let dot = 0.25 * d.s;
    for i in 0..3 {
        let y = if d.still {
            0.
        } else {
            let t = d.cycles + (3 - i) as f64 / 3.;
            let p = if t.floor() as i64 % 2 == 1 {
                1. - t.fract()
            } else {
                t.fract()
            };
            0.28 - ease_in_out(p)
        };
        d.dot(
            ID,
            d.x + dot / 2. + i as f64 * 0.45 * d.s,
            d.y + d.s / 2. + y * dot,
            dot / 2.,
            1.,
        );
    }
}

pub(super) fn gather(d: &mut Frame) {
    let (cx, cy) = d.center();
    let (block, gap) = (0.38 * d.s, 0.24 * d.s);
    let (pull, turn) = if d.still {
        (0., 0.)
    } else {
        let p = d.at(0, 0);
        (
            frames(p, ease_in_out, &[(0., 0.), (0.3, 1.), (0.6, 1.), (1., 0.)]),
            frames(
                p,
                ease_in_out,
                &[(0., 0.), (0.3, 0.), (0.6, 90.), (1., 90.)],
            ),
        )
    };
    let inward = pull * 0.211 * block;
    let m = rotate(ID, turn, cx, cy);
    for i in 0..4 {
        let (col, row) = ((i % 2) as f64, (i / 2) as f64);
        let x = d.x + col * (block + gap) + (1. - 2. * col) * inward;
        let y = d.y + row * (block + gap) + (1. - 2. * row) * inward;
        d.rounded(m, x, y, block, block, 0.14 * d.s, 0., 1.);
    }
}

pub(super) fn leap(d: &mut Frame) {
    // loading.dev rounds this indicator's dimensions to whole logical pixels.
    let dot = (0.22 * d.s).round();
    let gap = ((d.s - dot) / 2.).floor();
    let top = ((d.s - dot) / 2.).round();
    let left = d.s - dot - 2. * gap;
    let (mx, my) = (d.x + left + gap + dot / 2., d.y + top + dot / 2.);
    for i in 0..3 {
        let (x, angle) = if d.still {
            (i as f64 * gap, 0.)
        } else {
            let p = d.at(i, 3);
            (
                frames(
                    p,
                    ease_in_out,
                    &[(0., 0.), (0.3333, 0.), (0.6666, -gap), (1., -2. * gap)],
                ),
                frames(
                    p,
                    ease_in_out,
                    &[(0., 0.), (0.3333, 180.), (0.6666, 180.), (1., 180.)],
                ),
            )
        };
        let (sin, cos) = (angle + 180.).to_radians().sin_cos();
        d.dot(ID, mx + x + gap * cos, my + gap * sin, dot / 2., 1.);
    }
}

pub(super) fn ripple(d: &mut Frame) {
    let (cx, cy) = d.center();
    for i in 0..3 {
        let (k, alpha) = if d.still {
            ((i + 1) as f64 / 3., 0.4)
        } else {
            let mut p = d.at(i, 3);
            if d.options.direction == RippleDirection::In {
                p = 1. - p;
            }
            let e = ease_out(p);
            (e, 1. - e)
        };
        if k > 0. {
            let r = d.s / 2. * k;
            d.hoop(ID, cx, cy, r, r - 0.08 * d.s * k, alpha);
        }
    }
}

pub(super) fn wave(d: &mut Frame) {
    let w = 0.12 * d.s;
    for i in 0..5 {
        let height = d.s
            * if d.still {
                0.4 + 0.15 * i as f64
            } else {
                frames(d.at(i, 5), ease_in_out, &[(0., 0.3), (0.5, 1.), (1., 0.3)])
            };
        let offset = match d.options.origin {
            WaveOrigin::Bottom => d.s - height,
            WaveOrigin::Center => (d.s - height) / 2.,
        };
        d.rounded(
            ID,
            d.x + i as f64 * (d.s - w) / 4.,
            d.y + offset,
            w,
            height,
            w / 2.,
            0.,
            1.,
        );
    }
}
