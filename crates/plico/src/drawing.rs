//! Vector drawing in a layout container's local logical coordinates.

use crate::{Changes, Color, Engine, Entity, UiContext};
pub use kurbo::{Affine, BezPath, Point, Rect, RoundedRect, Shape};
use std::{sync::Arc, time::Duration};
mod trim;
pub use trim::trim_path;

/// A filled or stroked path in a drawing.
#[derive(Debug, Clone, PartialEq)]
pub enum PathPaint {
    Fill {
        color: Color,
        opacity: f32,
    },
    TransformedFill {
        transform: Affine,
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
    RoundedStroke {
        rect: RoundedRect,
        color: Color,
        opacity: f32,
        width: f64,
    },
    ArcStroke {
        arc: kurbo::Arc,
        color: Color,
        opacity: f32,
        width: f64,
        cap: kurbo::Cap,
    },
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

    /// Fill a small rigid shape that will move or rotate. A renderer may
    /// sample higher-resolution coverage in local coordinates between frames.
    pub fn fill_transformed_path(
        &mut self,
        path: BezPath,
        transform: Affine,
        color: Color,
        opacity: f32,
    ) {
        if transform.is_finite()
            && transform.determinant() != 0.
            && opacity.is_finite()
            && opacity > 0.
            && path.is_finite()
            && !path.elements().is_empty()
        {
            self.commands.push(DrawingCommand::Path(
                path,
                PathPaint::TransformedFill {
                    transform,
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

    /// Stroke rounded geometry centered on its fractional outline.
    pub fn stroke_rounded_rect_with_opacity(
        &mut self,
        rect: RoundedRect,
        color: Color,
        opacity: f32,
        width: f64,
    ) {
        if rect.is_finite()
            && rect.width() > 0.
            && rect.height() > 0.
            && width.is_finite()
            && width > 0.
            && opacity.is_finite()
            && opacity > 0.
        {
            self.commands.push(DrawingCommand::RoundedStroke {
                rect,
                color,
                opacity: opacity.min(1.),
                width,
            });
        }
    }

    /// Stroke an open arc at fractional coordinates with the given end caps.
    pub fn stroke_arc(
        &mut self,
        arc: kurbo::Arc,
        color: Color,
        opacity: f32,
        width: f64,
        cap: kurbo::Cap,
    ) {
        if arc.center.is_finite()
            && arc.radii.is_finite()
            && arc.radii.x > 0.
            && arc.radii.y > 0.
            && arc.start_angle.is_finite()
            && arc.x_rotation.is_finite()
            && arc.sweep_angle.is_finite()
            && arc.sweep_angle != 0.
            && width.is_finite()
            && width > 0.
            && opacity.is_finite()
            && opacity > 0.
        {
            self.commands.push(DrawingCommand::ArcStroke {
                arc,
                color,
                opacity: opacity.min(1.),
                width,
                cap,
            });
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

    /// Remove the commands while retaining their backing allocation.
    pub fn clear(&mut self) {
        self.commands.clear();
    }

    pub fn commands(&self) -> &[DrawingCommand] {
        &self.commands
    }
}

pub(crate) struct RetainedDrawing {
    pub(crate) list: Arc<Drawing>,
    pub(crate) epoch: u64,
}

pub(crate) struct DrawingAnimation {
    sample: Box<DrawingSampler>,
    sampled_at: Duration,
    spare: Option<Arc<Drawing>>,
}

type DrawingSampler = dyn Fn(Duration, &mut Drawing);

impl Engine {
    /// Enable paint-only sampling for a host that calls `sample_animated_drawings`.
    #[doc(hidden)]
    pub fn enable_retained_drawing_animation(&mut self) {
        self.retained_drawing_animation = true;
    }

    #[doc(hidden)]
    pub fn has_animated_drawings(&self) -> bool {
        !self.drawing_animations.is_empty()
    }

    /// Update retained drawings at the host clock and append their paint-dirty owners.
    #[doc(hidden)]
    pub fn sample_animated_drawings(&mut self, dirty: &mut Vec<Entity>) {
        let now = self.time().now;
        for (&entity, animation) in &mut self.drawing_animations {
            if animation.sampled_at == now {
                continue;
            }
            animation.sampled_at = now;
            let mut drawing = animation.spare.take().unwrap_or_default();
            if Arc::get_mut(&mut drawing).is_none() {
                // A host may still hold the retired snapshot.
                drawing = Arc::default();
            }
            let buffer = Arc::get_mut(&mut drawing).unwrap();
            buffer.clear();
            (animation.sample)(now, buffer);
            let retained = self.drawings.get_mut(&entity).unwrap();
            if retained.list != drawing {
                std::mem::swap(&mut retained.list, &mut drawing);
                dirty.push(entity);
            }
            animation.spare = Some(drawing);
        }
    }
}

impl UiContext<'_> {
    /// Paint local paths at the current container's content-box origin.
    ///
    /// This does not add layout nodes or contribute to intrinsic size.
    /// The host translates the drawing with its container and applies
    /// the container's clipping and opacity. If called more than once on
    /// the same container, the last drawing is used.
    pub fn draw(&mut self, drawing: impl Into<Arc<Drawing>>) {
        self.engine.drawing_animations.remove(&self.parent);
        self.set_drawing(drawing.into(), false);
    }

    /// Paint local vector commands sampled at the host's logical clock.
    ///
    /// Capture the drawing parameters by value. The host can sample the
    /// callback between declarations without running the view or layout.
    /// Use [`Self::draw`] for a paused or static drawing.
    pub fn draw_animated(&mut self, sample: impl Fn(Duration) -> Drawing + 'static) {
        self.draw_animated_into(move |now, drawing| *drawing = sample(now));
    }

    pub(crate) fn draw_animated_into(&mut self, sample: impl Fn(Duration, &mut Drawing) + 'static) {
        let now = self.now();
        let mut drawing = Drawing::default();
        sample(now, &mut drawing);
        let drawing = Arc::new(drawing);
        if self.engine.retained_drawing_animation {
            self.set_drawing(drawing, true);
            self.engine.drawing_animations.insert(
                self.parent,
                DrawingAnimation {
                    sample: Box::new(sample),
                    sampled_at: now,
                    spare: None,
                },
            );
        } else {
            self.draw(drawing);
            self.request_animation_frame();
        }
    }

    fn set_drawing(&mut self, list: Arc<Drawing>, animated: bool) {
        let changed = if !animated && list.commands().is_empty() {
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
