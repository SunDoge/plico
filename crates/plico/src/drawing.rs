//! Vector drawing in a layout container's local logical coordinates.

use crate::{Changes, Color, UiContext};
pub use kurbo::{BezPath, Point, Rect};
use std::sync::Arc;

/// A filled or stroked path in a drawing.
#[derive(Debug, Clone, PartialEq)]
pub enum PathPaint {
    Fill { color: Color, opacity: f32 },
    Stroke { color: Color, width: f64 },
}

/// Ordered vector commands painted behind the container's children.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    paths: Vec<(BezPath, PathPaint)>,
}

impl Drawing {
    pub fn fill(&mut self, path: BezPath, color: Color) {
        self.fill_with_opacity(path, color, 1.);
    }

    pub fn fill_with_opacity(&mut self, path: BezPath, color: Color, opacity: f32) {
        if opacity.is_finite() && opacity > 0. && path.is_finite() && !path.elements().is_empty() {
            self.paths.push((
                path,
                PathPaint::Fill {
                    color,
                    opacity: opacity.min(1.),
                },
            ));
        }
    }

    pub fn stroke(&mut self, path: BezPath, color: Color, width: f64) {
        if width.is_finite() && width > 0. && path.is_finite() && !path.elements().is_empty() {
            self.paths.push((path, PathPaint::Stroke { color, width }));
        }
    }

    pub fn paths(&self) -> &[(BezPath, PathPaint)] {
        &self.paths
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
        let changed = if list.paths().is_empty() {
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
