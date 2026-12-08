//! Preserve analytical geometry without eagerly allocating a fallback path.

use kurbo::{BezPath, PathEl, Point, Rect, RoundedRect, Shape};
use std::{
    hash::{Hash, Hasher},
    sync::{Arc, OnceLock},
};

/// Geometry retained before path conversion; arbitrary paths remain arbitrary paths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrimitiveShape {
    /// An axis-aligned source rectangle.
    Rect(Rect),
    /// Source rectangle and its four exact circular corner radii.
    RoundedRect(RoundedRect),
    /// The open centerline of a stroked circular arc.
    CircularArc(kurbo::Arc),
}
#[derive(Clone, Debug, PartialEq)]
enum Geometry {
    Rect(Rect),
    RoundedRect(RoundedRect),
    CircularArc(kurbo::Arc),
    Path(Arc<RecordedPath>),
    RecordedContinuousBox(Arc<RecordedContinuousBox>),
}

/// A continuous box retained in local coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContinuousBox {
    /// Outer bounds in layout coordinates.
    pub rect: Rect,
    /// The outer radius shared by all four corners.
    pub radius: f32,
    /// Blend from circular to continuous corners.
    pub smoothing: f32,
    /// Inside border width, or zero to fill the box.
    pub width: f32,
}

#[derive(Clone, Debug)]
struct RecordedContinuousBox {
    geometry: ContinuousBox,
    fallback: OnceLock<PaintShape>,
}

impl RecordedContinuousBox {
    fn fallback(&self) -> &PaintShape {
        let ContinuousBox {
            rect,
            radius,
            smoothing,
            width,
        } = self.geometry;
        let radii = crate::style::CornerRadii::uniform(radius);
        self.fallback.get_or_init(|| {
            if width == 0. {
                crate::corner_shape::corner_shape(rect, radii, smoothing)
            } else {
                crate::corner_shape::corner_border(rect, radii, smoothing, width)
            }
        })
    }
}

impl PartialEq for RecordedContinuousBox {
    fn eq(&self, other: &Self) -> bool {
        self.geometry == other.geometry
    }
}

#[derive(Clone, Debug)]
struct RecordedPath {
    path: BezPath,
    bounds: OnceLock<Rect>,
    metadata: OnceLock<RecordedPathMetadata>,
}

impl RecordedPath {
    fn new(path: BezPath) -> Arc<Self> {
        Arc::new(Self {
            path,
            bounds: OnceLock::new(),
            metadata: OnceLock::new(),
        })
    }
}

/// Cached facts about an immutable recorded path's local-space control points.
#[derive(Clone, Copy, Debug)]
pub struct RecordedPathMetadata {
    /// Lookup hint for the exact recorded commands and coordinate bits.
    /// Callers must compare geometry before using a cache hit.
    pub content_hash: u64,
    /// Largest absolute coordinate, including control points. None for a
    /// path containing a NaN or infinity.
    pub max_abs_coordinate: Option<f64>,
    /// Whether the recording contains a line, quadratic, or cubic segment.
    pub has_segments: bool,
}

impl RecordedPathMetadata {
    fn new(elements: &[PathEl]) -> Self {
        let mut hash = rustc_hash::FxHasher::default();
        let mut all_finite = true;
        let mut max_abs_coordinate = 0.0_f64;
        let mut has_segments = false;
        for &element in elements {
            std::mem::discriminant(&element).hash(&mut hash);
            let (points, count) = match element {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => ([p, p, p], 1),
                PathEl::QuadTo(p, q) => ([p, q, q], 2),
                PathEl::CurveTo(p, q, r) => ([p, q, r], 3),
                PathEl::ClosePath => ([Point::ZERO; 3], 0),
            };
            has_segments |= !matches!(element, PathEl::MoveTo(_) | PathEl::ClosePath);
            for point in &points[..count] {
                all_finite &= point.x.is_finite() && point.y.is_finite();
                max_abs_coordinate = max_abs_coordinate.max(point.x.abs()).max(point.y.abs());
                point.x.to_bits().hash(&mut hash);
                point.y.to_bits().hash(&mut hash);
            }
        }
        Self {
            content_hash: hash.finish(),
            max_abs_coordinate: all_finite.then_some(max_abs_coordinate),
            has_segments,
        }
    }
}

impl PartialEq for RecordedPath {
    fn eq(&self, other: &Self) -> bool {
        // Only shortcut finite geometry, preserving normal float equality
        // for malformed recordings (including self-comparison with NaNs).
        (std::ptr::eq(self, other)
            && self
                .metadata
                .get()
                .is_some_and(|info| info.max_abs_coordinate.is_some()))
            || self.path == other.path
    }
}

/// Exact primitive geometry or an already flattened arbitrary path.
///
/// Rectangles and circular rounded rectangles stay analytical until a backend
/// actually asks for path elements. The primary wgpu backend consumes their
/// primitive metadata directly, so ordinary boxes allocate no fallback path.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintShape(Geometry, Sampling);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sampling {
    Snap,
    Fractional,
    ReuseCoverage,
}

impl PaintShape {
    /// Record exact source geometry when possible, flattening only arbitrary shapes.
    pub fn record(shape: &impl Shape, tolerance: f64) -> Self {
        if let Some(rect) = shape.as_rect() {
            return Self(Geometry::Rect(rect), Sampling::Snap);
        }
        if let Some(rounded) = shape.as_rounded_rect() {
            return Self(Geometry::RoundedRect(rounded), Sampling::Snap);
        }
        Self::from(shape.to_path(tolerance))
    }

    pub(crate) fn fractional_rounded_rect(rect: RoundedRect) -> Self {
        Self(Geometry::RoundedRect(rect), Sampling::Fractional)
    }

    pub(crate) fn circular_arc(arc: kurbo::Arc) -> Self {
        Self(Geometry::CircularArc(arc), Sampling::Fractional)
    }

    pub(crate) fn with_aligned_edges(mut self) -> Self {
        self.1 = Sampling::Fractional;
        self
    }

    /// Whether the analytical fill follows the pixel grid.
    pub fn snaps_to_pixels(&self) -> bool {
        self.1 == Sampling::Snap
    }

    pub(crate) fn reusable_path(path: kurbo::BezPath) -> Self {
        Self(
            Geometry::Path(RecordedPath::new(path)),
            Sampling::ReuseCoverage,
        )
    }

    /// Whether this path may reuse local-space coverage under a transform.
    pub fn reuses_coverage(&self) -> bool {
        self.1 == Sampling::ReuseCoverage
    }

    pub(crate) fn continuous_box(geometry: ContinuousBox) -> Self {
        Self(
            Geometry::RecordedContinuousBox(Arc::new(RecordedContinuousBox {
                geometry,
                fallback: OnceLock::new(),
            })),
            Sampling::Fractional,
        )
    }

    /// Continuous geometry for a solid fill or an even-odd border.
    pub fn continuous_geometry(&self) -> Option<ContinuousBox> {
        match &self.0 {
            Geometry::RecordedContinuousBox(ring) => Some(ring.geometry),
            _ => None,
        }
    }

    /// Original geometry, when supplied as an analytical shape.
    pub fn primitive(&self) -> Option<PrimitiveShape> {
        match self.0 {
            Geometry::Rect(rect) => Some(PrimitiveShape::Rect(rect)),
            Geometry::RoundedRect(rounded) => Some(PrimitiveShape::RoundedRect(rounded)),
            Geometry::CircularArc(arc) => Some(PrimitiveShape::CircularArc(arc)),
            Geometry::Path(_) | Geometry::RecordedContinuousBox(_) => None,
        }
    }

    /// Consume this record and materialize a compatible Bezier path.
    pub fn into_bez_path(self) -> BezPath {
        match self.0 {
            Geometry::Rect(rect) => rect.to_path(0.1),
            Geometry::RoundedRect(rounded) => rounded.to_path(0.1),
            Geometry::CircularArc(arc) => arc.to_path(0.025),
            Geometry::Path(path) => Arc::unwrap_or_clone(path).path,
            Geometry::RecordedContinuousBox(ring) => ring.fallback().clone().into_bez_path(),
        }
    }

    /// Summarize recorded geometry once per shared path. Analytical shapes
    /// do not materialize a fallback path for this query.
    pub fn recorded_path_metadata(&self) -> Option<RecordedPathMetadata> {
        let Geometry::Path(path) = &self.0 else {
            return None;
        };
        Some(
            *path
                .metadata
                .get_or_init(|| RecordedPathMetadata::new(path.path.elements())),
        )
    }

    /// Borrow recorded path elements without materializing analytical shapes.
    pub fn recorded_path_elements(&self) -> Option<&[PathEl]> {
        match &self.0 {
            Geometry::Path(path) => Some(path.path.elements()),
            Geometry::Rect(_)
            | Geometry::RoundedRect(_)
            | Geometry::CircularArc(_)
            | Geometry::RecordedContinuousBox(_) => None,
        }
    }
}

impl From<BezPath> for PaintShape {
    fn from(path: BezPath) -> Self {
        Self(Geometry::Path(RecordedPath::new(path)), Sampling::Snap)
    }
}

impl Shape for PaintShape {
    // Path consumers are fallback backends; one iterator box there is cheaper
    // and much smaller than carrying RoundedRect's 464-byte iterator through
    // every call. The wgpu primitive path never constructs this iterator.
    type PathElementsIter<'a> = Box<dyn Iterator<Item = PathEl> + 'a>;

    fn path_elements(&self, tolerance: f64) -> Self::PathElementsIter<'_> {
        match &self.0 {
            Geometry::Path(path) => Box::new(path.path.elements().iter().copied()),
            Geometry::RecordedContinuousBox(ring) => ring.fallback().path_elements(tolerance),
            Geometry::Rect(rect) => Box::new(rect.path_elements(tolerance)),
            Geometry::RoundedRect(rounded) => Box::new(rounded.path_elements(tolerance)),
            Geometry::CircularArc(arc) => Box::new(arc.path_elements(tolerance.min(0.025))),
        }
    }

    fn area(&self) -> f64 {
        match &self.0 {
            Geometry::Rect(rect) => rect.area(),
            Geometry::RoundedRect(rounded) => rounded.area(),
            Geometry::CircularArc(arc) => arc.area(),
            Geometry::Path(path) => path.path.area(),
            Geometry::RecordedContinuousBox(ring) => ring.fallback().area(),
        }
    }

    fn perimeter(&self, accuracy: f64) -> f64 {
        match &self.0 {
            Geometry::Rect(rect) => rect.perimeter(accuracy),
            Geometry::RoundedRect(rounded) => rounded.perimeter(accuracy),
            Geometry::CircularArc(arc) => arc.perimeter(accuracy),
            Geometry::Path(path) => path.path.perimeter(accuracy),
            Geometry::RecordedContinuousBox(ring) => ring.fallback().perimeter(accuracy),
        }
    }

    fn winding(&self, point: Point) -> i32 {
        match &self.0 {
            Geometry::Rect(rect) => rect.winding(point),
            Geometry::RoundedRect(rounded) => rounded.winding(point),
            Geometry::CircularArc(arc) => arc.winding(point),
            Geometry::Path(path) => path.path.winding(point),
            Geometry::RecordedContinuousBox(ring) => ring.fallback().winding(point),
        }
    }

    fn bounding_box(&self) -> Rect {
        match &self.0 {
            Geometry::Rect(rect) => *rect,
            Geometry::RoundedRect(rounded) => rounded.rect(),
            Geometry::CircularArc(arc) => arc.bounding_box(),
            Geometry::Path(path) => *path.bounds.get_or_init(|| path.path.bounding_box()),
            Geometry::RecordedContinuousBox(ring) => ring.geometry.rect,
        }
    }

    fn as_rect(&self) -> Option<Rect> {
        match self.0 {
            Geometry::Rect(rect) => Some(rect),
            _ => None,
        }
    }

    fn as_rounded_rect(&self) -> Option<RoundedRect> {
        match self.0 {
            Geometry::RoundedRect(rounded) => Some(rounded),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_exact_geometry_without_guessing_arbitrary_paths() {
        let rect = Rect::new(1., 2., 81., 42.);
        let rounded = rect.to_rounded_rect((3., 5., 7., 9.));
        let source = PaintShape::record(&rounded, 0.1);
        assert_eq!(
            source.primitive(),
            Some(PrimitiveShape::RoundedRect(rounded))
        );
        assert_eq!(source.to_path(0.1), rounded.to_path(0.1));
        let path: PaintShape = rounded.to_path(0.1).into();
        assert_eq!(path.primitive(), None);
        assert_eq!(path.to_path(0.1), source.to_path(0.1));
        assert_eq!(PaintShape::record(&rect, 0.1).as_rect(), Some(rect));
    }

    #[test]
    fn continuous_geometry_does_not_build_a_path_until_needed() {
        let rect = Rect::new(1., 2., 81., 42.);
        let shape = PaintShape::continuous_box(ContinuousBox {
            rect,
            radius: 8.,
            smoothing: 1.,
            width: 1.,
        });
        let Geometry::RecordedContinuousBox(record) = &shape.0 else {
            unreachable!();
        };
        assert_eq!(shape.bounding_box(), rect);
        assert!(shape.recorded_path_metadata().is_none());
        assert!(shape.recorded_path_elements().is_none());
        assert!(record.fallback.get().is_none());
        let reference = crate::corner_shape::corner_border(
            rect,
            crate::style::CornerRadii::uniform(8.),
            1.,
            1.,
        );
        assert_eq!(shape.to_path(0.1), reference.to_path(0.1));
        assert!(record.fallback.get().is_some());
    }

    #[test]
    fn primitives_materialize_only_when_a_path_consumer_requests_elements() {
        let rect = Rect::new(1., 2., 81., 42.);
        let shape = PaintShape::record(&rect, 0.1);
        assert!(matches!(shape.0, Geometry::Rect(_)));
        assert_eq!(
            shape.path_elements(0.1).collect::<Vec<_>>(),
            rect.to_path(0.1).elements()
        );
    }

    #[test]
    fn recorded_metadata_describes_the_exact_commands_and_control_points() {
        let mut path = BezPath::new();
        path.move_to((2., 3.));
        path.quad_to((-128., 32.), (16., 20.));
        let shape = PaintShape::from(path.clone());
        let info = shape.recorded_path_metadata().unwrap();
        assert_eq!(info.max_abs_coordinate, Some(128.));
        assert!(info.has_segments);
        assert_eq!(shape, shape.clone());
        assert_eq!(
            PaintShape::from(path.clone())
                .recorded_path_metadata()
                .unwrap()
                .content_hash,
            info.content_hash
        );
        path.line_to((4., 5.));
        assert_ne!(
            PaintShape::from(path)
                .recorded_path_metadata()
                .unwrap()
                .content_hash,
            info.content_hash
        );
    }

    #[test]
    fn cached_metadata_preserves_nonfinite_path_equality() {
        let mut path = BezPath::new();
        path.move_to((f64::NAN, 2.));
        let shape = PaintShape::from(path);
        let info = shape.recorded_path_metadata().unwrap();
        assert!(info.max_abs_coordinate.is_none());
        assert!(!info.has_segments);
        assert_ne!(shape, shape.clone());
    }
}
