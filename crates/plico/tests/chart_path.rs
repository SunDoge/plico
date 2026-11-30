use std::f64::consts::{FRAC_PI_2, TAU};

use kurbo::{ParamCurve, PathEl, Point, Rect, Shape, Vec2};
use plico::chart::{Curve, area, line, line_into, nearest, pie, polar, sector, slice_at};

#[test]
fn step_curves_keep_their_direction_and_non_finite_samples_break_the_path() {
    let plot = Rect::new(10., 20., 110., 100.);
    let samples = [[0., 0.], [1., 1.]];
    let from = PathEl::MoveTo(Point::new(10., 100.));
    let to = PathEl::LineTo(Point::new(110., 20.));
    assert_eq!(
        line(plot, &samples, Curve::StepAfter).elements(),
        [from, PathEl::LineTo(Point::new(110., 100.)), to]
    );
    assert_eq!(
        line(plot, &samples, Curve::StepBefore).elements(),
        [from, PathEl::LineTo(Point::new(10., 20.)), to]
    );
    let mut path = line(plot, &samples, Curve::Step);
    assert_eq!(
        path.elements(),
        [
            from,
            PathEl::LineTo(Point::new(60., 100.)),
            PathEl::LineTo(Point::new(60., 20.)),
            to,
        ]
    );
    line_into(
        &mut path,
        plot,
        &[
            [0., 0.],
            [0.25, 0.25],
            [0.5, f32::INFINITY],
            [0.75, 0.75],
            [1., 1.],
        ],
        Curve::Linear,
    );
    assert_eq!(
        path.elements(),
        [
            from,
            PathEl::LineTo(Point::new(35., 80.)),
            PathEl::MoveTo(Point::new(85., 40.)),
            to,
        ]
    );
}

#[test]
fn monotone_line_does_not_overshoot_and_area_closes_each_defined_run() {
    let plot = Rect::new(0., 0., 100., 100.);
    let line = line(
        plot,
        &[[0., 0.2], [0.2, 0.8], [0.7, 0.4], [1., 0.6]],
        Curve::Monotone,
    );
    assert_eq!(line.segments().count(), 3);
    for segment in line.segments() {
        let lo = segment.start().y.min(segment.end().y);
        let hi = segment.start().y.max(segment.end().y);
        assert!((1..100).all(|i| (lo..=hi).contains(&segment.eval(i as f64 / 100.).y)));
    }
    let result = area(
        plot,
        &[0., 0.25, 0.5, 0.75, 1.],
        Some(&[0.25; 5]),
        &[0.75, 0.75, f32::NAN, 0.75, 0.75],
        Curve::StepAfter,
    );
    assert_eq!(
        result
            .elements()
            .iter()
            .filter(|el| **el == PathEl::ClosePath)
            .count(),
        2
    );
    assert!(result.contains(Point::new(10., 50.)));
    assert!(result.contains(Point::new(90., 50.)));
    assert!(!result.contains(Point::new(50., 50.)));
    assert!(!result.contains(Point::new(10., 90.)));
}

#[test]
fn sectors_start_at_twelve_and_leave_a_hole_and_padded_gap() {
    let slices = pie(&[1., 1.], 0.2);
    let location = Point::new(100., 120.);
    assert_eq!(polar(location, 10., 0.), Point::new(100., 110.));
    assert_eq!(polar(location, 10., FRAC_PI_2).x, 110.);
    let path = sector(location, 10., 40., slices[0]);
    assert!(path.contains(Point::new(130., 120.)));
    assert!(!path.contains(Point::new(103., 120.)));
    assert!(!path.contains(Point::new(100., 90.)));
    assert!(!path.contains(Point::new(70., 120.)));
    assert_eq!(slice_at(&slices, Vec2::new(30., 0.), 10., 40.), Some(0));
    assert_eq!(slice_at(&slices, Vec2::new(-30., 0.), 10., 40.), Some(1));
    assert_eq!(slice_at(&slices, Vec2::ZERO, 10., 40.), None);
    let large = pie(&[f64::MAX; 2], 0.);
    assert!((large[1].end - TAU).abs() < 1e-12);
    assert_eq!(nearest(&[0., 0.5, 1.], 0.75), Some(1));
    assert_eq!(nearest(&[], 0.), None);
}
