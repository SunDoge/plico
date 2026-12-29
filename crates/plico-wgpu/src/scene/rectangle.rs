//! Classify rectangular fills and strokes while preparing the actual quad.
//! A gradient is validated and converted just once, without a probe quad.
use super::{QuadPayloads, geometry, scaled_quad, snap_quad_rect, uniform_axes};
use crate::{Error, Quad, Result};
use kurbo::{Affine, Rect};
use peniko::Brush;
use plico_renderer::{PaintCommand, PaintShape};

pub(super) enum Draw {
    Empty,
    Quad(usize),
    Path,
}

pub(super) fn prepare(
    command: &PaintCommand,
    shape: &PaintShape,
    transform: Affine,
    clip: Rect,
    index: usize,
    quads: &mut QuadPayloads,
) -> Result<Draw> {
    let Some((rect, radii)) = geometry(shape) else {
        return Ok(Draw::Path);
    };
    let Some((scale, origin)) = uniform_axes(transform) else {
        return Ok(Draw::Path);
    };
    let q = match command {
        PaintCommand::Fill {
            brush,
            brush_transform,
            ..
        } => {
            if brush_transform.is_some_and(|t| t != Affine::IDENTITY) {
                if matches!(brush, Brush::Gradient(_)) {
                    return Ok(Draw::Path);
                }
                return Err(Error::unsupported(index, "brush transform"));
            }
            let mut q = scaled_quad(rect, radii, scale, origin, clip);
            // Match MyGO's Painter.snap for analytical UI
            // chrome. Text and arbitrary paths keep their
            // subpixel positions; rectangles, rounded
            // rectangles and their gradients get crisp,
            // independently rounded physical edges.
            if shape.snaps_to_pixels() {
                snap_quad_rect(&mut q);
            }
            if !apply_brush(&mut q, brush, rect) {
                return Ok(Draw::Path);
            }
            if rect.width() <= 0. || rect.height() <= 0. {
                return Ok(Draw::Empty);
            }
            q
        }
        PaintCommand::Stroke {
            style,
            brush,
            brush_transform,
            ..
        } => {
            if !style.dash_pattern.is_empty()
                || style.join == kurbo::Join::Bevel
                || matches!(brush, Brush::Gradient(_))
            {
                return Ok(Draw::Path);
            }
            if brush_transform.is_some_and(|t| t != Affine::IDENTITY) {
                return Err(Error::unsupported(index, "transformed/dashed stroke"));
            }
            let Brush::Solid(color) = brush else {
                return Err(Error::unsupported(index, "non-solid stroke"));
            };
            let half = style.width * 0.5;
            // The outer edge keeps the arc of every rounded corner.
            // A round join rounds the square corners too; a miter
            // join leaves them sharp. Bevels have no quad form.
            let outer_radii = if style.join == kurbo::Join::Round {
                radii.map(|radius| radius + half)
            } else if style.join == kurbo::Join::Miter {
                radii.map(|radius| if radius > 0. { radius + half } else { 0. })
            } else {
                return Err(Error::unsupported(index, "beveled rectangle stroke"));
            };
            let mut q = scaled_quad(rect.inset(half), outer_radii, scale, origin, clip);
            let physical_width = style.width * scale;
            // MyGO snaps box edges and rounds every non-zero border
            // to at least one physical pixel. A fixed logical 0.5
            // offset only aligns at 1×; at 1.25×/1.5× it otherwise
            // spreads a checkbox rim across adjacent pixels.
            q.border_width = if shape.snaps_to_pixels() {
                snap_quad_rect(&mut q);
                physical_width.round().max(1.) as f32
            } else {
                physical_width as f32
            };
            q.border_color = color.components;
            q
        }
        _ => unreachable!("only fills and strokes can draw a rectangle"),
    };
    Ok(Draw::Quad(quads.push(q)))
}

fn apply_brush(q: &mut Quad, brush: &Brush, local: Rect) -> bool {
    match brush {
        Brush::Solid(color) => q.colors = [color.components; 2],
        Brush::Gradient(gradient) => {
            use peniko::{Extend, GradientKind};
            let GradientKind::Linear(line) = &gradient.kind else {
                return false;
            };
            if gradient.stops.len() != 2
                || gradient.stops[0].offset != 0.
                || gradient.stops[1].offset != 1.
                || gradient.extend != Extend::Pad
                || gradient.interpolation_cs != peniko::color::ColorSpaceTag::Srgb
                || gradient
                    .stops
                    .iter()
                    .any(|s| !s.color.flags.missing().is_empty())
            {
                return false;
            }
            let a = gradient.stops[0]
                .color
                .to_alpha_color::<peniko::color::Srgb>();
            let b = gradient.stops[1]
                .color
                .to_alpha_color::<peniko::color::Srgb>();
            if a.components
                .iter()
                .chain(b.components.iter())
                .any(|v| !v.is_finite() || !(0. ..=1.).contains(v))
            {
                return false;
            }
            q.gradient_premultiplied = gradient.interpolation_alpha_space
                == peniko::InterpolationAlphaSpace::Premultiplied;
            q.colors = [a.components, b.components];
            q.gradient = [
                ((line.start.x - local.x0) / local.width()) as f32,
                ((line.start.y - local.y0) / local.height()) as f32,
                ((line.end.x - local.x0) / local.width()) as f32,
                ((line.end.y - local.y0) / local.height()) as f32,
            ];
        }
        _ => return false,
    }
    true
}
