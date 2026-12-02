//! Vector drawing in a layout container's local logical coordinates.

use crate::{Changes, Color, UiContext};
pub use kurbo::{Affine, BezPath, Point, Rect, RoundedRect, Shape};
use std::sync::Arc;
mod trim;
pub use trim::trim_path;

/// A filled or stroked path in a drawing.
#[derive(Debug, Clone, PartialEq)]
pub enum PathPaint {
    Fill {
        color: Color,
        opacity: f32,
    },
    Stroke {
        color: Color,
        width: f64,
        opacity: f32,
    },
    Conic {
        center: Point,
        angle: f64,
        stops: Arc<[GradientStop]>,
    },
}

/// The color and opacity at a normalized position in a gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub offset: f32,
    pub color: Color,
    pub opacity: f32,
}

/// A drawing operation in local logical coordinates.
#[derive(Debug, Clone, PartialEq)]
pub enum DrawingCommand {
    Path(BezPath, PathPaint),
    RoundedFill(RoundedRect, Color, f32),
    PushTransform(Affine),
    PopTransform,
    PushClip(BezPath),
    PopClip,
}

/// Ordered vector commands painted behind the container's children.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    commands: Vec<DrawingCommand>,
}

impl Drawing {
    pub fn fill(&mut self, path: BezPath, color: Color) {
        self.fill_with_opacity(path, color, 1.);
    }

    pub fn fill_with_opacity(&mut self, path: BezPath, color: Color, opacity: f32) {
        if opacity.is_finite() && opacity > 0. && path.is_finite() && !path.elements().is_empty() {
            self.commands.push(DrawingCommand::Path(
                path,
                PathPaint::Fill {
                    color,
                    opacity: opacity.min(1.),
                },
            ));
        }
    }

    /// Fill a path with a clockwise conic gradient. The angle is in radians
    /// from twelve o'clock, and the center is in local drawing coordinates.
    pub fn fill_conic(&mut self, path: BezPath, center: Point, angle: f64, stops: &[GradientStop]) {
        if !path.is_finite()
            || path.elements().is_empty()
            || !center.is_finite()
            || !angle.is_finite()
            || stops.len() < 2
            || stops.iter().any(|stop| {
                !(0.0..=1.0).contains(&stop.offset) || !(0.0..=1.0).contains(&stop.opacity)
            })
            || stops.windows(2).any(|pair| pair[0].offset > pair[1].offset)
        {
            return;
        }
        self.commands.push(DrawingCommand::Path(
            path,
            PathPaint::Conic {
                center,
                angle,
                stops: stops.into(),
            },
        ));
    }

    pub fn stroke(&mut self, path: BezPath, color: Color, width: f64) {
        if width.is_finite() && width > 0. && path.is_finite() && !path.elements().is_empty() {
            self.commands.push(DrawingCommand::Path(
                path,
                PathPaint::Stroke {
                    color,
                    width,
                    opacity: 1.,
                },
            ));
        }
    }

    /// Fill exact rounded geometry at its fractional coordinates, like a path.
    pub fn fill_rounded_rect(&mut self, rect: RoundedRect, color: Color) {
        self.fill_rounded_rect_with_opacity(rect, color, 1.);
    }

    pub fn fill_rounded_rect_with_opacity(
        &mut self,
        rect: RoundedRect,
        color: Color,
        opacity: f32,
    ) {
        if rect.is_finite()
            && rect.width() > 0.
            && rect.height() > 0.
            && opacity.is_finite()
            && opacity > 0.
        {
            self.commands
                .push(DrawingCommand::RoundedFill(rect, color, opacity.min(1.)));
        }
    }

    /// Compose a local-to-parent transform with the current drawing coordinates.
    /// The transform applies to paths, strokes, gradients and nested clips.
    pub fn transformed(&mut self, transform: Affine, paint: impl FnOnce(&mut Self)) {
        if transform.is_finite() && transform.determinant() != 0. {
            self.commands.push(DrawingCommand::PushTransform(transform));
            paint(self);
            self.commands.push(DrawingCommand::PopTransform);
        }
    }

    /// Paint a group inside a local path using the nonzero winding rule.
    pub fn clip(&mut self, path: BezPath, paint: impl FnOnce(&mut Self)) {
        if path.is_finite() && !path.elements().is_empty() {
            self.commands.push(DrawingCommand::PushClip(path));
            paint(self);
            self.commands.push(DrawingCommand::PopClip);
        }
    }

    pub fn commands(&self) -> &[DrawingCommand] {
        &self.commands
    }
}

pub(crate) struct RetainedDrawing {
    pub(crate) list: Arc<Drawing>,
    pub(crate) epoch: u64,
}

impl UiContext<'_> {
    /// Paint local paths at the current container's content-box origin.
    ///
    /// This does not add layout nodes or contribute to intrinsic size.
    /// The host translates the drawing with its container and applies
    /// the container's clipping and opacity. If called more than once on
    /// the same container, the last drawing is used.
    pub fn draw(&mut self, drawing: impl Into<Arc<Drawing>>) {
        let list = drawing.into();
        let changed = if list.commands().is_empty() {
            self.engine.drawings.remove(&self.parent).is_some()
        } else if let Some(current) = self.engine.drawings.get_mut(&self.parent) {
            current.epoch = self.engine.epoch;
            if current.list == list {
                false
            } else {
                current.list = list;
                true
            }
        } else {
            self.engine.drawings.insert(
                self.parent,
                RetainedDrawing {
                    list,
                    epoch: self.engine.epoch,
                },
            );
            true
        };
        if changed {
            self.engine
                .nodes
                .get_mut(self.parent)
                .unwrap()
                .pending_changes |= Changes::PAINT;
        }
    }
}
