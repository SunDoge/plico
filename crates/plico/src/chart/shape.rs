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
    let mut segments = Vec::new();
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
            let points: Vec<_> = run.iter().map(project).collect();
            interpolate(&points, curve, &mut segments);
            append(path, &segments);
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
    let mut path = BezPath::new();
    let mut top = Vec::new();
    let mut bottom = Vec::new();
    let mut segments = Vec::new();
    let mut i = 0;
    while i < count {
        if !defined(i) {
            i += 1;
            continue;
        }
        top.clear();
        bottom.clear();
        while i < count && defined(i) {
            top.push(Point::new(x(plot, xs[i]), y(plot, upper[i])));
            bottom.push(Point::new(x(plot, xs[i]), y(plot, low(i))));
            i += 1;
        }
        path.move_to(top[0]);
        interpolate(&top, curve, &mut segments);
        append(&mut path, &segments);
        path.line_to(*bottom.last().unwrap());
        interpolate(&bottom, curve, &mut segments);
        for n in (0..segments.len()).rev() {
            let from = if n == 0 {
                bottom[0]
            } else {
                segments[n - 1].to
            };
            match segments[n].controls {
                Some([first, second]) => path.curve_to(second, first, from),
                None => path.line_to(from),
            }
        }
        path.close_path();
    }
    path
}

#[derive(Clone, Copy)]
struct Segment {
    to: Point,
    controls: Option<[Point; 2]>,
}

fn interpolate(points: &[Point], curve: Curve, output: &mut Vec<Segment>) {
    output.clear();
    if curve == Curve::Monotone && points.len() >= 3 {
        let mut slopes = Vec::with_capacity(points.len());
        slopes.push(0.);
        slopes.extend(points.windows(3).map(|p| monotone_slope(p[0], p[1], p[2])));
        slopes[0] = end_slope(points[0], points[1], slopes[1]);
        let last = points.len() - 1;
        slopes.push(end_slope(points[last - 1], points[last], slopes[last - 1]));
        for (i, pair) in points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let dx = (b.x - a.x) / 3.;
            output.push(Segment {
                to: b,
                controls: Some([
                    a + Vec2::new(dx, dx * slopes[i]),
                    b - Vec2::new(dx, dx * slopes[i + 1]),
                ]),
            });
        }
        return;
    }
    let mut segment = |to| output.push(Segment { to, controls: None });
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        match curve {
            Curve::StepAfter => segment(Point::new(b.x, a.y)),
            Curve::StepBefore => segment(Point::new(a.x, b.y)),
            Curve::Step => {
                let middle = (a.x + b.x) * 0.5;
                segment(Point::new(middle, a.y));
                segment(Point::new(middle, b.y));
            }
            Curve::Linear | Curve::Monotone => {}
        }
        segment(b);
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

fn append(path: &mut BezPath, segments: &[Segment]) {
    for segment in segments {
        match segment.controls {
            Some([first, second]) => path.curve_to(first, second, segment.to),
            None => path.line_to(segment.to),
        }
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
