//! Shared scene encoding for Plico vector drawings.

use plico::{
    Theme,
    drawing::{Drawing, DrawingCommand, PathPaint},
};

use crate::Scene;

/// Paint vector commands into the scene in logical coordinates.
pub fn paint(scene: &mut Scene, drawing: &Drawing, theme: &Theme) {
    use kurbo::{Affine, Stroke};

    let tint = |color, opacity| crate::style::resolve_color(theme, color).multiply_alpha(opacity);
    let mut transform = Affine::IDENTITY;
    let mut stack = Vec::new();
    for command in drawing.commands() {
        match command {
            DrawingCommand::Path(path, paint) => match paint {
                PathPaint::Fill { color, opacity } => {
                    scene.fill_transformed(transform, tint(*color, *opacity), path)
                }
                PathPaint::TransformedFill {
                    transform: local,
                    color,
                    opacity,
                } => scene.fill_reusable_path(
                    transform * *local,
                    path.clone(),
                    tint(*color, *opacity),
                    None,
                ),
                PathPaint::Stroke {
                    color,
                    width,
                    opacity,
                } => scene.stroke_transformed(
                    &Stroke::new(*width),
                    transform,
                    tint(*color, *opacity),
                    path,
                ),
                PathPaint::Conic {
                    center,
                    angle,
                    stops,
                } => {
                    let mut brush = peniko::Gradient::new_sweep(*center, 0., std::f32::consts::TAU);
                    for stop in stops.iter() {
                        brush
                            .stops
                            .push((stop.offset, tint(stop.color, stop.opacity)).into());
                    }
                    let rotation =
                        Affine::rotate_about(*angle - std::f64::consts::FRAC_PI_2, *center);
                    scene.fill_reusable_path(transform, path.clone(), &brush, Some(rotation));
                }
            },
            DrawingCommand::RoundedFill(rect, color, opacity) => {
                let color = tint(*color, *opacity);
                scene.fill_fractional_rounded_rect(transform, *rect, color);
            }
            DrawingCommand::RoundedStroke {
                rect,
                color,
                opacity,
                width,
            } => scene.stroke_fractional_rounded_rect(
                transform,
                *rect,
                tint(*color, *opacity),
                *width,
            ),
            DrawingCommand::ArcStroke {
                arc,
                color,
                opacity,
                width,
                cap,
            } => scene.stroke_circular_arc(transform, *arc, tint(*color, *opacity), *width, *cap),
            DrawingCommand::PushTransform(local) => {
                stack.push(transform);
                transform *= *local;
            }
            DrawingCommand::PopTransform => {
                transform = stack.pop().expect("balanced Drawing transforms");
            }
            DrawingCommand::PushClip(path) => scene.push_clip_layer(transform, path),
            DrawingCommand::PopClip => scene.pop_layer(),
        }
    }
}
