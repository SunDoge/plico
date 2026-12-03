//! Geometry of the SVG Clock hand, Radar beam and Trace's rounded track.
use super::*;
use kurbo::PathEl;
use std::sync::OnceLock;

pub(super) fn clock_hand() -> BezPath {
    static HAND: OnceLock<BezPath> = OnceLock::new();
    HAND.get_or_init(build_clock_hand).clone()
}

fn build_clock_hand() -> BezPath {
    let mut p = BezPath::new();
    p.move_to((11.1937, 2.92061));
    p.curve_to((10.5206, 2.49739), (9.77304, 2.21397), (8.9954, 2.08314));
    p.curve_to((8.45076, 1.99151), (8., 2.44772), (8., 3.));
    p.line_to((8., 7.20324));
    p.curve_to((8., 7.49211), (8.12492, 7.76686), (8.34259, 7.95677));
    p.line_to((11.8999, 11.0603));
    p.curve_to((12.3287, 11.4344), (12.9913, 11.378), (13.2643, 10.8787));
    p.curve_to((13.6356, 10.1998), (13.8736, 9.45248), (13.9617, 8.67713));
    p.curve_to((14.0892, 7.55433), (13.8971, 6.41834), (13.4074, 5.39993));
    p.curve_to((12.9177, 4.38152), (12.1503, 3.5221), (11.1937, 2.92061));
    p.close_path();
    p
}

pub(super) fn radar_beam(d: &mut Frame, m: Affine) {
    const MIN_BANDS: usize = 6;
    const MAX_BANDS: usize = 40;
    static BEAMS: [OnceLock<Box<[RadarBand]>>; MAX_BANDS - MIN_BANDS + 1] =
        [const { OnceLock::new() }; MAX_BANDS - MIN_BANDS + 1];
    let count = (5. * d.s / 16. / 1.5)
        .ceil()
        .clamp(MIN_BANDS as f64, MAX_BANDS as f64) as usize;
    // The band count is the only input that changes the local outline.
    for band in BEAMS[count - MIN_BANDS].get_or_init(|| radar_bands(count)) {
        d.fill_transformed(m, band.path.clone(), band.opacity);
    }
}

struct RadarBand {
    path: BezPath,
    opacity: f64,
}

fn radar_bands(n: usize) -> Box<[RadarBand]> {
    let inner = 3.;
    let outer = 8.;
    let solid = outer * 0.3334;
    let center = Point::new(8., 8.);
    let (ix, iy) = (10.4707 - 8., 9.69922 - 8.);
    let (dx, dy) = (14.249 - 8. - ix, 12.9951 - 8. - iy);
    let opacity = |r: f64| (1. - (r - solid) / (outer - solid)).clamp(0., 1.);
    let band = |k| inner + (outer - inner) * (k as f64 - 0.5) / n as f64;
    (1..=n)
        .map(|k| {
            let beyond = if k < n { opacity(band(k + 1)) } else { 0. };
            let alpha = 1. - (1. - opacity(band(k))) / (1. - beyond);
            let r = inner + (outer - inner) * k as f64 / n as f64;
            let a = dx * dx + dy * dy;
            let b = 2. * (ix * dx + iy * dy);
            let c = ix * ix + iy * iy - r * r;
            let u = ((-b + (b * b - 4. * a * c).max(0.).sqrt()) / (2. * a)).clamp(0., 1.);
            let end = (iy + u * dy).atan2(ix + u * dx);
            let mut path = BezPath::new();
            path.move_to((8., 8. - inner));
            add_arc(&mut path, center, r, -FRAC_PI_2, end + FRAC_PI_2, false);
            let start = iy.atan2(ix);
            add_arc(&mut path, center, inner, start, -FRAC_PI_2 - start, false);
            path.close_path();
            RadarBand {
                path,
                opacity: alpha,
            }
        })
        .collect()
}

const SIDE: f64 = 17.5;
const RADIUS: f64 = 4.;
const STRAIGHT: f64 = SIDE - 2. * RADIUS;
const LENGTH: f64 = 4. * STRAIGHT + TAU * RADIUS;
const WIDTH: f64 = 2.5;

fn track_point(distance: f64) -> (Point, f64) {
    let quarter = LENGTH / 4.;
    let side = (distance / quarter).floor().min(3.) as usize;
    let u = distance - side as f64 * quarter;
    let direction = side as f64 * FRAC_PI_2;
    let starts = [(5.25, 1.25), (18.75, 5.25), (14.75, 18.75), (1.25, 14.75)];
    let (x, y) = starts[side];
    let (sin, cos) = direction.sin_cos();
    if u <= STRAIGHT {
        return (Point::new(x + u * cos, y + u * sin), direction);
    }
    let a = direction - FRAC_PI_2 + (u - STRAIGHT) / RADIUS;
    (
        Point::new(
            x + STRAIGHT * cos - RADIUS * sin + RADIUS * a.cos(),
            y + STRAIGHT * sin + RADIUS * cos + RADIUS * a.sin(),
        ),
        a + FRAC_PI_2,
    )
}

pub(super) fn trace(d: &mut Frame) {
    let v = d.view(20.);
    d.rounded(v, 0., 0., 20., 20., RADIUS + WIDTH / 2., WIDTH, 0.2);
    let progress = if d.still {
        0.
    } else {
        d.turn(d.at(0, 0), false) * LENGTH
    };
    dashes(LENGTH, 16., LENGTH - 16., -progress, |from, to| {
        let n = ((to - from) / 0.4).ceil() as usize + 1;
        let point = |i| track_point(from + (to - from) * i as f64 / (n - 1) as f64);
        if d.options.cap == Cap::Flat {
            // Both edges use the same samples. Store the second edge in
            // reverse order to preserve winding and every original vertex.
            let mut elements = vec![PathEl::ClosePath; 2 * n + 1];
            for i in 0..n {
                let (p, dir) = point(i);
                let (sin, cos) = dir.sin_cos();
                let edge =
                    |side| Point::new(p.x - side * WIDTH / 2. * sin, p.y + side * WIDTH / 2. * cos);
                elements[i] = if i == 0 {
                    PathEl::MoveTo(edge(-1.))
                } else {
                    PathEl::LineTo(edge(-1.))
                };
                elements[2 * n - 1 - i] = PathEl::LineTo(edge(1.));
            }
            d.fill(v, BezPath::from_vec(elements), 1.);
        } else {
            let mut path = BezPath::with_capacity(n);
            for i in 0..n {
                let (p, _) = point(i);
                if i == 0 {
                    path.move_to(p)
                } else {
                    path.line_to(p)
                }
            }
            d.stroke_path(v, path, WIDTH, 1.);
        }
    });
}
