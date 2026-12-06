//! Paint windows over the original shaped lines, following MyGO's viewport
//! drawing in ui/richtext/paint.go at 1cda950d. Keep Parley's full layout for
//! bidi, hit testing and caret geometry.

use super::TextContext;
use crate::{PaintCommand, Scene};
use kurbo::{Affine, Rect, Shape};
use parley::Layout;

pub(super) type InkMeasure = dyn FnMut(&PaintCommand) -> Option<Rect>;

pub(super) struct GlyphWindows {
    windows: Vec<Window>,
    bands: Vec<Band>,
}

struct Window {
    scene: Scene,
    ink: Option<Rect>,
}

struct Band {
    prefix_bottom: f64,
    suffix_top: f64,
}

impl GlyphWindows {
    const LINES_PER_WINDOW: usize = 16;
    const WINDOWS_PER_BAND: usize = 16;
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
        Self::from_windows(windows)
    }

    fn from_windows(windows: Vec<Window>) -> Self {
        if windows.len() < 4 * Self::WINDOWS_PER_BAND {
            return Self {
                windows,
                bands: Vec::new(),
            };
        }
        let mut bands = Vec::with_capacity(windows.len().div_ceil(Self::WINDOWS_PER_BAND));
        let mut bottom = f64::NEG_INFINITY;
        for group in windows.chunks(Self::WINDOWS_PER_BAND) {
            let mut top = f64::INFINITY;
            for window in group {
                match window.ink {
                    Some(ink) if ink.is_zero_area() => {}
                    Some(ink) => {
                        top = top.min(ink.y0);
                        bottom = bottom.max(ink.y1);
                    }
                    None => {
                        top = f64::NEG_INFINITY;
                        bottom = f64::INFINITY;
                    }
                }
            }
            bands.push(Band {
                prefix_bottom: bottom,
                suffix_top: top,
            });
        }

        // Tall glyphs can extend into neighboring bands. Keep both bounds
        // monotonic so the search is independent of visual overlap.
        let mut top = f64::INFINITY;
        for band in bands.iter_mut().rev() {
            top = top.min(band.suffix_top);
            band.suffix_top = top;
        }
        Self { windows, bands }
    }

    fn candidates(&self, viewport: Rect) -> &[Window] {
        if self.bands.is_empty() || !viewport.is_finite() {
            return &self.windows;
        }
        let first = self
            .bands
            .partition_point(|band| band.prefix_bottom <= viewport.y0);
        let end = self
            .bands
            .partition_point(|band| band.suffix_top < viewport.y1);
        if first >= end {
            return &[];
        }
        &self.windows
            [first * Self::WINDOWS_PER_BAND..(end * Self::WINDOWS_PER_BAND).min(self.windows.len())]
    }

    pub(super) fn append(&self, scene: &mut Scene, transform: Affine, viewport: Rect) {
        let viewport = transform.inverse().transform_rect_bbox(viewport);
        for window in self.candidates(viewport) {
            if window
                .ink
                .is_none_or(|ink| !ink.is_zero_area() && !ink.intersect(viewport).is_zero_area())
            {
                scene.append_cached_scene(window.scene.clone(), transform);
            }
        }
    }
}

#[cfg(test)]
mod tests;
