//! Paint windows over the original shaped lines, following MyGO's viewport
//! drawing in ui/richtext/paint.go at 1cda950d. Keep Parley's full layout for
//! bidi, hit testing and caret geometry.

use super::TextContext;
use crate::{PaintCommand, Scene};
use kurbo::{Affine, Rect, Shape};
use parley::Layout;

pub(super) type InkMeasure = dyn FnMut(&PaintCommand) -> Option<Rect>;

pub(super) struct GlyphWindows(Vec<Window>);

struct Window {
    scene: Scene,
    ink: Option<Rect>,
}

impl GlyphWindows {
    const LINES_PER_WINDOW: usize = 16;
    pub(super) const MIN_LINES: usize = 2 * Self::LINES_PER_WINDOW;

    pub(super) fn new(layout: &Layout<[u8; 4]>, scale: f64, measure: &mut InkMeasure) -> Self {
        let mut windows = Vec::new();
        let mut lines = layout.lines();
        while lines.len() != 0 {
            let mut scene = Scene::new();
            TextContext::draw_lines_into(
                &mut scene,
                lines.by_ref().take(Self::LINES_PER_WINDOW),
                scale,
                Affine::IDENTITY,
                true,
                false,
            );
            let mut ink: Option<Rect> = None;
            let measured = scene.commands.iter().all(|command| {
                let bounds = match command {
                    PaintCommand::Fill {
                        shape, transform, ..
                    } => Some(
                        transform
                            .transform_rect_bbox(shape.bounding_box())
                            .inflate(1., 1.),
                    ),
                    _ => measure(command),
                };
                let Some(bounds) = bounds.filter(Rect::is_finite) else {
                    return false;
                };
                if !bounds.is_zero_area() {
                    ink = Some(ink.map_or(bounds, |prev| prev.union(bounds)));
                }
                true
            });
            windows.push(Window {
                scene,
                ink: measured.then(|| ink.unwrap_or(Rect::ZERO)),
            });
        }
        Self(windows)
    }

    pub(super) fn append(&self, scene: &mut Scene, transform: Affine, viewport: Rect) {
        let viewport = transform.inverse().transform_rect_bbox(viewport);
        for window in &self.0 {
            if window
                .ink
                .is_none_or(|ink| !ink.is_zero_area() && !ink.intersect(viewport).is_zero_area())
            {
                scene.append_cached_scene(window.scene.clone(), transform);
            }
        }
    }
}
