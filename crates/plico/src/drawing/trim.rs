//! Length-based path trim from MyGO ui/path.go at 2b2ff53d (MIT).
use super::{BezPath, Color, Drawing, DrawingCommand, PathPaint};
use kurbo::{ParamCurve, ParamCurveArclen, segments};
use std::ops::Range;

const TOLERANCE: f64 = 1e-4;

fn trim(path: &BezPath, range: Range<f64>) -> (BezPath, f64) {
    let mut result = BezPath::new();
    if !path.is_finite() || !range.start.is_finite() || !range.end.is_finite() {
        return (result, 0.);
    }
    let total: f64 = path.segments().map(|s| s.arclen(TOLERANCE)).sum();
    let lo = range.start.clamp(0., 1.) * total;
    let hi = range.end.clamp(0., 1.) * total;
    if lo >= hi {
        return (result, 0.);
    }
    let mut at = 0.;
    for contour in path.subpaths() {
        let mut started = false;
        for seg in segments(contour.iter().copied()) {
            let length = seg.arclen(TOLERANCE);
            let end = at + length;
            if end > lo && length > 0. {
                let start_t = if lo <= at {
                    0.
                } else {
                    seg.inv_arclen(lo - at, TOLERANCE)
                };
                let end_t = if hi >= end {
                    1.
                } else {
                    seg.inv_arclen(hi - at, TOLERANCE)
                };
                let part = seg.subsegment(start_t..end_t);
                if !started {
                    result.move_to(part.start());
                    started = true;
                }
                result.push(part.as_path_el());
            }
            at = end;
            if at >= hi {
                return (result, hi - lo);
            }
        }
    }
    (result, hi - lo)
}

/// Keep the given fraction of total arc length, across all subpaths in order.
/// Curves retain their Bézier representation. Trimmed contours are open.
pub fn trim_path(path: &BezPath, range: Range<f64>) -> BezPath {
    trim(path, range).0
}

impl Drawing {
    /// Stroke a range of the path. Segments shorter than the stroke width
    /// fade proportionally so their round caps appear continuously.
    pub fn stroke_trimmed(&mut self, path: &BezPath, range: Range<f64>, color: Color, width: f64) {
        if !width.is_finite() || width <= 0. {
            return;
        }
        let (path, length) = trim(path, range);
        if length > 0. {
            self.commands.push(DrawingCommand::Path(
                path,
                PathPaint::Stroke {
                    color,
                    width,
                    opacity: (length / width).min(1.) as f32,
                },
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::{PathEl, Point};

    #[test]
    fn trim_crosses_contours_without_connecting_them_and_retains_curves() {
        let mut path = BezPath::new();
        path.move_to((0., 0.));
        path.line_to((10., 0.));
        path.move_to((20., 0.));
        path.quad_to((20., 10.), (30., 10.));
        path.close_path();
        let total: f64 = path.segments().map(|s| s.arclen(TOLERANCE)).sum();
        let part = trim_path(&path, 5. / total..15. / total);
        assert_eq!(
            &part.elements()[..3],
            &[
                PathEl::MoveTo(Point::new(5., 0.)),
                PathEl::LineTo(Point::new(10., 0.)),
                PathEl::MoveTo(Point::new(20., 0.))
            ]
        );
        assert!(matches!(part.elements()[3], PathEl::QuadTo(..)));
        assert!((part.segments().map(|s| s.arclen(TOLERANCE)).sum::<f64>() - 10.).abs() < 0.001);
        assert!(trim_path(&path, 0.8..0.2).elements().is_empty());
        assert!(
            !trim_path(&path, -1. ..2.)
                .elements()
                .contains(&PathEl::ClosePath)
        );
    }
}
