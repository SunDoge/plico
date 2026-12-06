// Translated from MyGO ui/chart/shape.go. See third_party/README.md.

use kurbo::{BezPath, Point, Rect, Vec2};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Convert a horizontal fraction to the plot's coordinates.
pub fn x(plot: Rect, fraction: f32) -> f64 {
    plot.x0 + f64::from(fraction) * plot.width()
}

/// Convert an upward fraction to the plot's coordinates.
pub fn y(plot: Rect, fraction: f32) -> f64 {
    plot.y0 + (1. - f64::from(fraction)) * plot.height()
}

/// Interpolation between chart samples.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    #[default]
    Linear,
    /// Steffen interpolation for x-ordered samples, without overshoot.
    Monotone,
    StepAfter,
    StepBefore,
    Step,
}

/// Build a line path from samples in normalized plot coordinates.
pub fn line(plot: Rect, samples: &[[f32; 2]], curve: Curve) -> BezPath {
    let mut path = BezPath::new();
    line_into(&mut path, plot, samples, curve);
    path
}

/// Replace an existing line path, reusing its storage. Non-finite samples break the path.
pub fn line_into(path: &mut BezPath, plot: Rect, samples: &[[f32; 2]], curve: Curve) {
    path.truncate(0);
    let project = |&[a, b]: &[f32; 2]| Point::new(x(plot, a), y(plot, b));
    for run in samples
        .split(|[a, b]| !a.is_finite() || !b.is_finite())
        .filter(|run| !run.is_empty())
    {
        path.move_to(project(&run[0]));
        if curve == Curve::Linear {
            for sample in &run[1..] {
                path.line_to(project(sample));
            }
        } else {
            append_curve::<false>(path, run.iter().map(project), curve);
        }
    }
}

/// Build the filled area between two series on a common x-axis. A missing
/// baseline uses the bottom of the plot. Each finite run closes separately.
pub fn area(
    plot: Rect,
    xs: &[f32],
    baseline: Option<&[f32]>,
    upper: &[f32],
    curve: Curve,
) -> BezPath {
    let count = xs
        .len()
        .min(upper.len())
        .min(baseline.map_or(xs.len(), <[f32]>::len));
    let low = |i| baseline.map_or(0., |values| values[i]);
    let defined = |i: usize| xs[i].is_finite() && upper[i].is_finite() && low(i).is_finite();
    let top = |i: usize| Point::new(x(plot, xs[i]), y(plot, upper[i]));
    let bottom = |i: usize| Point::new(x(plot, xs[i]), y(plot, low(i)));
    let mut path = BezPath::new();
    let mut i = 0;
    while i < count {
        if !defined(i) {
            i += 1;
            continue;
        }
        let start = i;
        while i < count && defined(i) {
            i += 1;
        }
        path.move_to(top(start));
        append_curve::<false>(&mut path, (start..i).map(top), curve);
        path.line_to(bottom(i - 1));
        append_curve::<true>(&mut path, (start..i).rev().map(bottom), curve);
        path.close_path();
    }
    path
}

fn append_curve<const REVERSE: bool>(
    path: &mut BezPath,
    mut points: impl ExactSizeIterator<Item = Point>,
    curve: Curve,
) {
    let Some(mut a) = points.next() else {
        return;
    };
    if curve == Curve::Monotone && points.len() >= 2 {
        append_monotone::<REVERSE>(path, a, points);
        return;
    }
    let curve = match (curve, REVERSE) {
        (Curve::StepAfter, true) => Curve::StepBefore,
        (Curve::StepBefore, true) => Curve::StepAfter,
        _ => curve,
    };
    for b in points {
        match curve {
            Curve::StepAfter => path.line_to(Point::new(b.x, a.y)),
            Curve::StepBefore => path.line_to(Point::new(a.x, b.y)),
            Curve::Step => {
                let middle = (a.x + b.x) * 0.5;
                path.line_to(Point::new(middle, a.y));
                path.line_to(Point::new(middle, b.y));
            }
            Curve::Linear | Curve::Monotone => {}
        }
        path.line_to(b);
        a = b;
    }
}

fn append_monotone<const REVERSE: bool>(
    path: &mut BezPath,
    mut a: Point,
    points: impl Iterator<Item = Point>,
) {
    let mut points = points.peekable();
    let mut b = points.next().unwrap();
    let slope = |a, b, c| {
        if REVERSE {
            monotone_slope(c, b, a)
        } else {
            monotone_slope(a, b, c)
        }
    };
    let end = |a, b, neighbor| {
        if REVERSE {
            end_slope(b, a, neighbor)
        } else {
            end_slope(a, b, neighbor)
        }
    };
    let mut before = end(a, b, slope(a, b, *points.peek().unwrap()));
    for c in points {
        let after = slope(a, b, c);
        append_cubic::<REVERSE>(path, a, b, before, after);
        a = b;
        b = c;
        before = after;
    }
    append_cubic::<REVERSE>(path, a, b, before, end(a, b, before));
}

fn append_cubic<const REVERSE: bool>(
    path: &mut BezPath,
    a: Point,
    b: Point,
    before: f64,
    after: f64,
) {
    if REVERSE {
        // Evaluate the lower edge with the same arithmetic as the forward
        // curve, then emit its control points in reverse winding order.
        let dx = (a.x - b.x) / 3.;
        path.curve_to(
            a - Vec2::new(dx, dx * before),
            b + Vec2::new(dx, dx * after),
            b,
        );
    } else {
        let dx = (b.x - a.x) / 3.;
        path.curve_to(
            a + Vec2::new(dx, dx * before),
            b - Vec2::new(dx, dx * after),
            b,
        );
    }
}

fn monotone_slope(a: Point, b: Point, c: Point) -> f64 {
    let h0 = b.x - a.x;
    let h1 = c.x - b.x;
    if h0 == 0. || h1 == 0. || h0 + h1 == 0. {
        return 0.;
    }
    let s0 = (b.y - a.y) / h0;
    let s1 = (c.y - b.y) / h1;
    if s0 == 0. || s1 == 0. || s0.is_sign_negative() != s1.is_sign_negative() {
        return 0.;
    }
    let p = (s0 * h1 + s1 * h0) / (h0 + h1);
    (2. * s0.abs().min(s1.abs()).min(p.abs() * 0.5)).copysign(s0)
}

fn end_slope(a: Point, b: Point, neighbor: f64) -> f64 {
    if a.x == b.x {
        neighbor
    } else {
        (3. * (b.y - a.y) / (b.x - a.x) - neighbor) * 0.5
    }
}

/// Find the nearest x position in sorted samples. Ties prefer the lower position.
pub fn nearest(xs: &[f32], fraction: f32) -> Option<usize> {
    if xs.is_empty() || !fraction.is_finite() {
        return None;
    }
    let right = xs.partition_point(|&value| value < fraction);
    if right == xs.len() || right > 0 && fraction - xs[right - 1] <= xs[right] - fraction {
        Some(right - 1)
    } else {
        Some(right)
    }
}

/// A slice running clockwise from twelve o'clock, in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    pub start: f64,
    pub end: f64,
    pub pad: f64,
}

impl Slice {
    pub const fn midpoint(self) -> f64 {
        (self.start + self.end) * 0.5
    }
}

/// Divide the circle proportionally among finite positive values, retaining input order.
pub fn pie(values: &[f64], pad: f64) -> Vec<Slice> {
    let positive = |v: f64| if v.is_finite() { v.max(0.) } else { 0. };
    let largest = values.iter().copied().map(positive).fold(0., f64::max);
    let count = values.len().max(1) as f64;
    let pad = if pad.is_finite() {
        pad.clamp(0., TAU / count)
    } else {
        0.
    };
    let weight = |v| {
        if largest > 0. {
            positive(v) / largest
        } else {
            0.
        }
    };
    let total = values.iter().copied().map(weight).sum::<f64>();
    let scale = if total > 0. {
        (TAU - values.len() as f64 * pad).max(0.) / total
    } else {
        0.
    };
    let mut start = 0.;
    values
        .iter()
        .map(|&value| {
            let end = (start + pad + weight(value) * scale).min(TAU);
            let slice = Slice { start, end, pad };
            start = end;
            slice
        })
        .collect()
}

/// Locate a polar point measured clockwise from twelve o'clock.
pub fn polar(center: Point, radius: f64, angle: f64) -> Point {
    center + Vec2::new(angle.sin(), -angle.cos()) * radius
}

/// Build the wedge or annular sector of a slice. Padding has a constant gap width.
pub fn sector(center: Point, inner: f64, outer: f64, slice: Slice) -> BezPath {
    let mut path = BezPath::new();
    if ![
        center.x,
        center.y,
        inner,
        outer,
        slice.start,
        slice.end,
        slice.pad,
    ]
    .iter()
    .all(|v| v.is_finite())
        || outer <= 0.
        || slice.end <= slice.start
    {
        return path;
    }
    let inner = inner.clamp(0., outer);
    let end = (slice.end - slice.start).min(TAU) + slice.start;
    let gap = slice.pad.max(0.) * inner.hypot(outer);
    let angles = |radius: f64| {
        let inset = if gap > 0. && radius > 0. {
            (gap / (2. * radius)).min(1.).asin()
        } else {
            0.
        };
        let inset = inset.min((end - slice.start) * 0.5);
        (slice.start + inset, end - inset)
    };
    let (start, end) = angles(outer);
    path.move_to(polar(center, outer, start));
    arc(&mut path, center, outer, start, end);
    if inner > 0. {
        let (start, end) = angles(inner);
        path.line_to(polar(center, inner, end));
        arc(&mut path, center, inner, end, start);
    } else {
        path.line_to(center);
    }
    path.close_path();
    path
}

fn arc(path: &mut BezPath, center: Point, radius: f64, start: f64, end: f64) {
    let count = ((end - start).abs() / FRAC_PI_2).ceil() as usize;
    if count == 0 {
        return;
    }
    let step = (end - start) / count as f64;
    let k = 4. / 3. * (step * 0.25).tan() * radius;
    for i in 0..count {
        let a = start + i as f64 * step;
        let b = start + (i + 1) as f64 * step;
        let from = polar(center, radius, a);
        let to = polar(center, radius, b);
        path.curve_to(
            from + k * Vec2::new(a.cos(), a.sin()),
            to - k * Vec2::new(b.cos(), b.sin()),
            to,
        );
    }
}

/// Find the slice at a point relative to the pie center, using its unpadded angles.
pub fn slice_at(slices: &[Slice], offset: Vec2, inner: f64, outer: f64) -> Option<usize> {
    if !(inner..=outer).contains(&offset.hypot()) {
        return None;
    }
    let angle = offset.x.atan2(-offset.y).rem_euclid(TAU);
    slices
        .iter()
        .position(|slice| (slice.start..slice.end).contains(&angle))
}
