//! Exact paint proof for ordinary Scene-builder scrollports.
use kurbo::{Affine, Rect, Shape};
use plico_renderer::{PaintCommand, PaintShape, PrimitiveShape};

pub(super) fn translated(previous: &PaintCommand, current: &PaintCommand, delta: Affine) -> bool {
    use PaintCommand::*;
    match (previous, current) {
        (
            Fill {
                fill,
                transform,
                brush,
                brush_transform: None,
                shape,
            },
            Fill {
                fill: other_fill,
                transform: other_transform,
                brush: other_brush,
                brush_transform: None,
                shape: other_shape,
            },
        ) => {
            fill == other_fill
                && matches!(brush, peniko::Brush::Solid(_))
                && brush == other_brush
                && same_shape(shape, delta * *transform, other_shape, *other_transform)
        }
        (
            PushClip { transform, clip },
            PushClip {
                transform: other_transform,
                clip: other_clip,
            },
        ) => same_shape(clip, delta * *transform, other_clip, *other_transform),
        (
            PushLayer {
                blend,
                alpha,
                transform,
                clip,
                filter: None,
            },
            PushLayer {
                blend: other_blend,
                alpha: other_alpha,
                transform: other_transform,
                clip: other_clip,
                filter: None,
            },
        ) => {
            blend == other_blend
                && alpha == other_alpha
                && match (clip, other_clip) {
                    (Some(clip), Some(other)) => {
                        same_shape(clip, delta * *transform, other, *other_transform)
                    }
                    (None, None) => true,
                    _ => false,
                }
        }
        (GlyphRun { .. }, GlyphRun { .. }) => {
            let mut shifted = previous.clone();
            if let GlyphRun { transform, .. } = &mut shifted {
                *transform = delta * *transform;
            }
            shifted == *current
        }
        (PopLayer, PopLayer) => true,
        (
            Paragraph { request, transform },
            Paragraph {
                request: other,
                transform: other_transform,
            },
        ) => request == other && delta * *transform == *other_transform,
        (
            BoxShadow {
                transform,
                rect,
                brush,
                radius,
                std_dev,
                corner_smoothing,
                snap_to_pixels,
                cast,
            },
            BoxShadow {
                transform: other_transform,
                rect: other_rect,
                brush: other_brush,
                radius: other_radius,
                std_dev: other_std_dev,
                corner_smoothing: other_smoothing,
                snap_to_pixels: other_snap,
                cast: other_cast,
            },
        ) => {
            brush == other_brush
                && radius == other_radius
                && std_dev == other_std_dev
                && corner_smoothing == other_smoothing
                && cast == other_cast
                && snap_to_pixels == other_snap
                && same_rect(*rect, delta * *transform, *other_rect, *other_transform)
        }
        _ => false,
    }
}

// Keep the linear part identical: radii, stroke-equivalent contours and
// Gaussian reach must retain their device-space size.
fn same_basis(a: Affine, b: Affine) -> bool {
    let [x, xy, yx, y, _, _] = a.as_coeffs();
    x > 0. && y > 0. && xy == 0. && yx == 0. && a.as_coeffs()[..4] == b.as_coeffs()[..4]
}

fn same_rect(a: Rect, at: Affine, b: Rect, bt: Affine) -> bool {
    same_basis(at, bt) && at.transform_rect_bbox(a) == bt.transform_rect_bbox(b)
}

fn same_shape(a: &PaintShape, at: Affine, b: &PaintShape, bt: Affine) -> bool {
    if !same_basis(at, bt) || a.snaps_to_pixels() != b.snaps_to_pixels() {
        return false;
    }
    match (a.primitive(), b.primitive()) {
        (Some(PrimitiveShape::Rect(a)), Some(PrimitiveShape::Rect(b))) => same_rect(a, at, b, bt),
        (Some(PrimitiveShape::RoundedRect(a)), Some(PrimitiveShape::RoundedRect(b))) => {
            a.radii() == b.radii() && same_rect(a.rect(), at, b.rect(), bt)
        }
        (Some(PrimitiveShape::CircularArc(a)), Some(PrimitiveShape::CircularArc(b))) => {
            a.radii == b.radii
                && a.start_angle == b.start_angle
                && a.sweep_angle == b.sweep_angle
                && a.x_rotation == b.x_rotation
                && at * a.center == bt * b.center
        }
        (None, None) => a
            .path_elements(0.1)
            .map(|part| at * part)
            .eq(b.path_elements(0.1).map(|part| bt * part)),
        _ => false,
    }
}
