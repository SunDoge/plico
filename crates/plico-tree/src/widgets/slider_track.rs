//! Shared slider geometry and painting. Tick layout follows MyGO ui/widgets.go.

use kurbo::{Affine, Circle, Point, Rect, Stroke};
use peniko::Fill;
use plico::NumericRange;
use plico_renderer::{Scene, corner_shape::corner_shape, style::CornerRadii};

use crate::{Color, PaintCx, style::resolve_color};

const THUMB_STROKE: f64 = 1.5;

pub(super) struct Track {
    rect: Rect,
    vertical: bool,
    pub length: f64,
    pub inset: f64,
    radius: f64,
    center: f64,
}

impl Track {
    pub fn new(rect: Rect, vertical: bool, ticks: usize) -> Self {
        let (length, cross) = if vertical {
            (rect.height(), rect.width())
        } else {
            (rect.width(), rect.height())
        };
        let cross_for_thumb = if ticks > 0 {
            (cross - 8.).max(0.)
        } else {
            cross
        };
        let outline = THUMB_STROKE * 0.5;
        let radius = (length.min(cross_for_thumb) * 0.5 - outline).clamp(0., 8.);
        Self {
            rect,
            vertical,
            length,
            inset: (radius + outline).min(length * 0.5),
            radius,
            center: cross_for_thumb * 0.5,
        }
    }

    pub(super) fn with_inset(mut self, inset: f64) -> Self {
        self.inset = inset.min(self.length * 0.5);
        self
    }

    pub fn position(&self, fraction: f64) -> f64 {
        self.inset + fraction * (self.length - 2. * self.inset)
    }

    pub fn offset(&self, x: f64, y: f64) -> f64 {
        if self.vertical {
            self.rect.y1 - y
        } else {
            x - self.rect.x0
        }
    }

    pub fn fraction(&self, axis: f64) -> f64 {
        let travel = self.length - 2. * self.inset;
        if travel <= 0. {
            0.
        } else {
            ((axis - self.inset) / travel).clamp(0., 1.)
        }
    }

    pub fn center(&self, offset: f64) -> Point {
        if self.vertical {
            Point::new(self.rect.x0 + self.center, self.rect.y1 - offset)
        } else {
            Point::new(self.rect.x0 + offset, self.rect.y0 + self.center)
        }
    }

    pub fn paint(&self, cx: &PaintCx<'_>, scene: &mut Scene, range: NumericRange) {
        let span = |from, to| {
            let start = self.center(from);
            let end = self.center(to);
            if self.vertical {
                Rect::new(start.x - 2., end.y, start.x + 2., start.y)
            } else {
                Rect::new(start.x, start.y - 2., end.x, start.y + 2.)
            }
        };
        let mut fill = |rect: Rect, color| {
            if rect.width() > 0. && rect.height() > 0. {
                let shape = corner_shape(rect, CornerRadii::uniform(2.), 0.);
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    resolve_color(cx.theme(), color),
                    None,
                    &shape,
                );
            }
        };
        fill(span(self.inset, self.length - self.inset), Color::Border);
        let first = self.position(range.fraction());
        let (from, to) = range.high.map_or((self.inset, first), |high| {
            (first, self.position(range.fraction_of(high)))
        });
        fill(span(from, to), Color::Accent);

        let ticks = range.tick_count();
        let brush = resolve_color(cx.theme(), Color::Muted).multiply_alpha(0.6);
        for i in 0..ticks {
            let center =
                self.center(self.position(i as f64 / ticks.saturating_sub(1).max(1) as f64));
            let start = self.inset + 2.;
            let end = start + 4.;
            let tick = if self.vertical {
                Rect::new(
                    center.x + start,
                    center.y - 0.5,
                    center.x + end,
                    center.y + 0.5,
                )
            } else {
                Rect::new(
                    center.x - 0.5,
                    center.y + start,
                    center.x + 0.5,
                    center.y + end,
                )
            };
            scene.fill(Fill::NonZero, Affine::IDENTITY, brush, None, &tick);
        }
    }

    pub fn paint_thumb(&self, cx: &PaintCx<'_>, scene: &mut Scene, offset: f64, held: f64) {
        paint_thumb(cx, scene, self.center(offset), self.radius, held);
    }
}

pub(super) fn paint_thumb(
    cx: &PaintCx<'_>,
    scene: &mut Scene,
    center: Point,
    radius: f64,
    held: f64,
) {
    let thumb = Circle::new(center, radius * (1. + 0.35 * held));
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        peniko::Color::WHITE.multiply_alpha((1. - held) as f32),
        None,
        &thumb,
    );
    let outline = if cx.focus_visible() {
        Color::Focus
    } else {
        Color::Border
    };
    scene.stroke(
        &Stroke::new(THUMB_STROKE),
        Affine::IDENTITY,
        resolve_color(cx.theme(), outline),
        None,
        &thumb,
    );
}

pub(super) fn cross_size(range: NumericRange) -> f32 {
    if range.tick_count() > 0 { 32. } else { 24. }
}
